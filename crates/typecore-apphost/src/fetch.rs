//! Reading a file over HTTP for an app: what it fetches once the person asked for it (a font
//! group, a list a page shows, a program the person installs). A file comes in parts, and the
//! reading ends between any two of them when the reader wants no more ([`Transport::get`]).
//! What is fetched, whether it is the right file and where it is kept is the caller's.
//!
//! Bound: a server that gives no connection, no answer or no further part within the limits
//! below ends the reading ([`TransportFailure::Network`]), so a job that reads through this ends
//! on its own. The size of a body is the caller's to bound, in the parts it is handed.

use std::io::Read;
use std::time::Duration;

use ureq::{Agent, Error};

/// How long a connection may take to stand.
const CONNECT: Duration = Duration::from_secs(20);
/// How long a server may take to answer a request, and to send the next part of a body.
const SILENCE: Duration = Duration::from_secs(60);
/// The bytes read at a time.
const PART: usize = 64 * 1024;

/// Why a file could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportFailure {
    /// The server has no such file (404).
    Missing,
    /// The request or the reading failed.
    Network,
}

/// Reads a file's bytes from an address.
pub trait Transport: Send + Sync {
    /// Reads `url`, handing each part of the body to `part` as it comes, which answers whether
    /// to go on. Answers whether the body was read to its end.
    ///
    /// # Errors
    ///
    /// [`TransportFailure::Missing`] when the server has no such file,
    /// [`TransportFailure::Network`] when the request or the reading failed.
    fn get(&self, url: &str, part: &mut dyn FnMut(&[u8]) -> bool)
    -> Result<bool, TransportFailure>;
}

/// The desktop's transport, through `ureq` with the certificates it carries.
pub struct HttpTransport {
    agent: Agent,
}

impl HttpTransport {
    /// A transport whose requests name the app by `user_agent` (`<app>/<version>`).
    #[must_use]
    pub fn new(user_agent: &str) -> Self {
        HttpTransport::with(user_agent, false)
    }

    /// The same, which reads from no address but an `https` one, a redirect's included: for a
    /// file that is run or trusted once it is here.
    #[must_use]
    pub fn https_only(user_agent: &str) -> Self {
        HttpTransport::with(user_agent, true)
    }

    fn with(user_agent: &str, https_only: bool) -> Self {
        let config = Agent::config_builder()
            .user_agent(user_agent)
            .https_only(https_only)
            .timeout_connect(Some(CONNECT))
            .timeout_recv_response(Some(SILENCE))
            .timeout_per_read(Some(SILENCE))
            .build();
        HttpTransport {
            agent: config.into(),
        }
    }
}

impl Transport for HttpTransport {
    fn get(
        &self,
        url: &str,
        part: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Result<bool, TransportFailure> {
        let response = self.agent.get(url).call().map_err(|e| match e {
            Error::StatusCode(404) => TransportFailure::Missing,
            other => {
                log::warn!("a file could not be fetched from {url}: {other}");
                TransportFailure::Network
            }
        })?;
        let mut body = response.into_body();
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
    }
}
