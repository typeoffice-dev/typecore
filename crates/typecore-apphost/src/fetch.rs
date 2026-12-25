//! Reading a file over HTTP for an app: what it fetches once the person asked for it (a font
//! group, a list a page shows, a program the person installs). A file comes in parts, and the
//! reading ends between any two of them when the reader wants no more ([`Transport::get`]).
//! What is fetched, whether it is the right file and where it is kept is the caller's.
//!
//! Bound: a server that gives no connection, no answer or no further part within the limits
//! below ends the reading ([`TransportFailure::Network`]), so a job that reads through this ends
//! on its own. The size of a body is the caller's to bound, in the parts it is handed.

use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

use rustls::crypto::{CryptoProvider, ring};
use ureq::config::{Config, ConfigBuilder};
use ureq::http::header::LOCATION;
use ureq::http::{Response, Uri};
use ureq::tls::TlsConfig;
use ureq::typestate::AgentScope;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};
use ureq::{Agent, Body, Error};

use crate::web_folder::WebFolder;

/// How long a connection may take to stand.
const CONNECT: Duration = Duration::from_secs(20);
/// How long a server may take to answer a request, and to send the next part of a body.
const SILENCE: Duration = Duration::from_secs(60);
/// The bytes read at a time.
const PART: usize = 64 * 1024;
/// How often a server may send one request on inside a folder.
const SENT_ON: usize = 5;

/// Why a file could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportFailure {
    /// The server has no such file (404).
    Missing,
    /// The request or the reading failed.
    Network,
    /// The server sent the request on to an address outside the folder it is read from
    /// ([`HttpTransport::within`]).
    Elsewhere,
}

/// Reads a file's bytes from an address.
pub trait Transport: Send + Sync {
    /// Reads `url`, handing each part of the body to `part` as it comes, which answers whether
    /// to go on. Answers whether the body was read to its end.
    ///
    /// # Errors
    ///
    /// [`TransportFailure::Missing`] when the server has no such file,
    /// [`TransportFailure::Network`] when the request or the reading failed,
    /// [`TransportFailure::Elsewhere`] when a transport of one folder is sent out of it.
    fn get(&self, url: &str, part: &mut dyn FnMut(&[u8]) -> bool)
    -> Result<bool, TransportFailure>;
}

/// The desktop's transport, through `ureq` with the certificates it carries.
pub struct HttpTransport {
    agent: Agent,
    /// The folder every address lies in, for a transport that reads from one alone.
    within: Option<WebFolder>,
}

impl HttpTransport {
    /// A transport whose requests name the app by `user_agent` (`<app>/<version>`).
    #[must_use]
    pub fn new(user_agent: &str) -> Self {
        HttpTransport::with(user_agent, false, None)
    }

    /// The same, which reads from no address but an `https` one, a redirect's included: for a
    /// file that is run or trusted once it is here.
    #[must_use]
    pub fn https_only(user_agent: &str) -> Self {
        HttpTransport::with(user_agent, true, None)
    }

    /// The same, which reads the files of `folder` alone: a request a server sends on is
    /// followed inside the folder and nowhere else.
    #[must_use]
    pub fn within(user_agent: &str, folder: WebFolder) -> Self {
        HttpTransport::with(user_agent, false, Some(folder))
    }

    fn with(user_agent: &str, https_only: bool, within: Option<WebFolder>) -> Self {
        let tls = TlsConfig::builder().unversioned_rustls_crypto_provider(cryptography());
        let config = Agent::config_builder()
            .tls_config(tls.build())
            .user_agent(user_agent)
            .https_only(https_only)
            .timeout_connect(Some(CONNECT))
            .timeout_recv_response(Some(SILENCE))
            .timeout_per_read(Some(SILENCE));
        // Where a request is sent on inside a folder is judged here ([`HttpTransport::asked`]).
        let config = match within {
            Some(_) => config.max_redirects(0),
            None => config,
        };
        let here = within.as_ref().is_some_and(WebFolder::is_of_this_machine);
        let agent = match here {
            true => of_this_machine(config),
            false => config.build().into(),
        };
        HttpTransport { agent, within }
    }

    /// The answer to a request of `url`, after the server sent it on where it did.
    fn asked(&self, url: &str) -> Result<Response<Body>, TransportFailure> {
        let ask = |url: &str| {
            self.agent.get(url).call().map_err(|e| match e {
                Error::StatusCode(404) => TransportFailure::Missing,
                other => {
                    log::warn!("a file could not be fetched from {url}: {other}");
                    TransportFailure::Network
                }
            })
        };
        let Some(folder) = &self.within else {
            return ask(url);
        };
        let mut at = folder
            .sent_on(url, url)
            .ok_or(TransportFailure::Elsewhere)?;
        for _ in 0..=SENT_ON {
            let response = ask(&at)?;
            if !response.status().is_redirection() {
                return Ok(response);
            }
            let to = response
                .headers()
                .get(LOCATION)
                .and_then(|to| to.to_str().ok());
            at = to.and_then(|to| folder.sent_on(&at, to)).ok_or_else(|| {
                log::warn!("the request of {at} was sent out of {folder}");
                TransportFailure::Elsewhere
            })?;
        }
        log::warn!("the request of {url} was sent on more than {SENT_ON} times");
        Err(TransportFailure::Network)
    }
}

/// The cryptography of an `https` connection: that of `ring`.
#[expect(
    deprecated,
    reason = "ring offers no key exchange that holds against a quantum computer; aws-lc, which does, needs an assembler on Windows and has licenses the apps do not carry"
)]
fn cryptography() -> Arc<CryptoProvider> {
    Arc::new(ring::default_provider())
}

/// An agent whose requests reach this machine and no other: no proxy is handed them, and a name
/// is found where it leads here alone.
fn of_this_machine(config: ConfigBuilder<AgentScope>) -> Agent {
    let config = config.proxy(None).build();
    Agent::with_parts(config, DefaultConnector::default(), ThisMachine::default())
}

/// Finds the addresses of this machine a name leads to, and none of another: the system may
/// lead `localhost` anywhere.
#[derive(Debug, Default)]
struct ThisMachine(DefaultResolver);

impl Resolver for ThisMachine {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, Error> {
        let mut here = self.empty();
        let found = self.0.resolve(uri, config, timeout)?;
        for address in found.iter().filter(|a| a.ip().is_loopback()) {
            here.push(*address);
        }
        match here.is_empty() {
            true => Err(Error::HostNotFound),
            false => Ok(here),
        }
    }
}

impl Transport for HttpTransport {
    fn get(
        &self,
        url: &str,
        part: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Result<bool, TransportFailure> {
        let mut body = self.asked(url)?.into_body();
        let mut reader = body.as_reader();
        let mut buffer = vec![0_u8; PART];
        loop {
            let read = reader.read(&mut buffer).map_err(|e| {
                log::warn!("a file from {url} could not be read: {e}");
                TransportFailure::Network
            })?;
            if read == 0 {
                return Ok(true);
            }
            if !part(&buffer[..read]) {
                return Ok(false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::thread;

    use ureq::Proxy;

    /// A server on this machine that answers one request per answer given, and its address.
    fn serving(answers: Vec<String>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port of this machine");
        let address = listener.local_addr().expect("its address");
        thread::spawn(move || {
            for answer in answers {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut head = BufReader::new(stream.try_clone().expect("the same stream"));
                let mut line = String::new();
                while head.read_line(&mut line).is_ok_and(|n| n > 2) {
                    line.clear();
                }
                let _ = stream.write_all(answer.as_bytes());
            }
        });
        format!("http://{address}/file")
    }

    fn answer(status: &str, body: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    #[test]
    fn a_body_comes_in_parts_until_its_end_or_until_the_reader_wants_no_more() {
        let body = "x".repeat(PART * 3);
        let url = serving(vec![answer("200 OK", &body), answer("200 OK", &body)]);
        let transport = HttpTransport::new("typecore-tests/1");
        let mut read = 0;
        assert_eq!(
            transport.get(&url, &mut |part| {
                read += part.len();
                true
            }),
            Ok(true)
        );
        assert_eq!(read, body.len());
        assert_eq!(transport.get(&url, &mut |_| false), Ok(false));
    }

    #[test]
    fn a_file_the_server_lacks_is_told_from_a_request_that_failed() {
        let url = serving(vec![
            answer("404 Not Found", ""),
            answer("500 Internal Server Error", ""),
        ]);
        let transport = HttpTransport::new("typecore-tests/1");
        assert_eq!(
            transport.get(&url, &mut |_| true),
            Err(TransportFailure::Missing)
        );
        assert_eq!(
            transport.get(&url, &mut |_| true),
            Err(TransportFailure::Network)
        );
    }

    #[test]
    fn a_transport_of_https_alone_asks_no_other_address() {
        let url = serving(vec![answer("200 OK", "file")]);
        let mut read = 0;
        assert_eq!(
            HttpTransport::https_only("typecore-tests/1").get(&url, &mut |part| {
                read += part.len();
                true
            }),
            Err(TransportFailure::Network)
        );
        assert_eq!(read, 0);
        // Over `https` a server that speaks no TLS gives no file.
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port of this machine");
        let address = listener.local_addr().expect("its address");
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.write_all(answer("200 OK", "file").as_bytes());
            }
        });
        let url = format!("https://{address}/file");
        assert_eq!(
            HttpTransport::https_only("typecore-tests/1").get(&url, &mut |_| true),
            Err(TransportFailure::Network)
        );
    }

    #[test]
    fn what_is_read_over_http_reaches_this_machine_and_no_other() {
        // Nothing listens at the proxy: a request handed to it would fail.
        let proxy = Proxy::new("http://127.0.0.1:1").expect("a proxy");
        let agent = of_this_machine(Agent::config_builder().proxy(Some(proxy)));
        let url = serving(vec![answer("200 OK", "file"), answer("200 OK", "file")]);
        for url in [url.replace("127.0.0.1", "localhost"), url] {
            let answered = agent.get(&url).call().expect("an answer of this machine");
            assert_eq!(answered.status(), 200, "{url}");
        }
        for other in ["http://192.0.2.1:9/file", "http://[2001:db8::1]:9/file"] {
            let refused = agent.get(other).call();
            assert!(matches!(refused, Err(Error::HostNotFound)), "{other}");
        }
    }

    #[test]
    fn a_transport_of_a_folder_is_sent_on_inside_it_alone() {
        let sent = |to: &str| {
            format!(
                "HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
        };
        let read = |answers: Vec<String>| {
            let at = serving(answers).replace("/file", "/team/file");
            let folder =
                WebFolder::new(at.trim_end_matches("file"), "list.json").expect("a folder");
            let transport = HttpTransport::within("typecore-tests/1", folder);
            let mut body = Vec::new();
            let end = transport.get(&at, &mut |part| {
                body.extend_from_slice(part);
                true
            });
            (end, body)
        };
        let inside = read(vec![sent("/team/2/file"), answer("200 OK", "file")]);
        assert_eq!(inside, (Ok(true), b"file".to_vec()));
        for out in ["/other/file", "https://elsewhere.example.com/team/file"] {
            assert_eq!(
                read(vec![sent(out)]),
                (Err(TransportFailure::Elsewhere), Vec::new())
            );
        }
        let round = read((0..=SENT_ON).map(|_| sent("file")).collect());
        assert_eq!(round, (Err(TransportFailure::Network), Vec::new()));
        // An address outside the folder is not asked at all.
        let folder = WebFolder::new("http://127.0.0.1:9/team", "list.json").expect("a folder");
        assert_eq!(
            HttpTransport::within("typecore-tests/1", folder)
                .get("http://127.0.0.1:9/other/file", &mut |_| true),
            Err(TransportFailure::Elsewhere)
        );
    }
}
