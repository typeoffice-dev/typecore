//! A folder on a web server that an app reads files from ([`WebFolder`]): its address as a
//! person typed it, checked, and which addresses lie inside it. A file is asked for by its path
//! from the folder, and a server that sends the request on may send it to another place inside
//! the folder alone ([`HttpTransport::within`](crate::fetch::HttpTransport::within)).

use std::fmt;

use url::{Host, Url};

/// Why an address is no folder files are read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderRefusal {
    /// It reads as no address, or one of no server.
    Unreadable,
    /// It is not read over `https`; `http` serves this machine alone.
    NotSecure,
    /// It holds a user name or a password, which would be kept with the address and sent.
    Credentials,
    /// It goes on after its path (`?…`, `#…`), so no file stands under it.
    Query,
}

/// A folder on a web server, over `https`, or over `http` on this machine.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WebFolder {
    /// Ends in `/`.
    address: Url,
}

impl WebFolder {
    /// The folder at `address`. The address of the file `index` in it names the folder too.
    ///
    /// # Errors
    ///
    /// The address is none files are read from.
    pub fn new(address: &str, index: &str) -> Result<WebFolder, FolderRefusal> {
        let mut address = Url::parse(address.trim()).map_err(|_| FolderRefusal::Unreadable)?;
        if address.host().is_none() {
            return Err(FolderRefusal::Unreadable);
        }
        if !address.username().is_empty() || address.password().is_some() {
            return Err(FolderRefusal::Credentials);
        }
        if !is_secure(&address) {
            return Err(FolderRefusal::NotSecure);
        }
        if address.query().is_some() || address.fragment().is_some() {
            return Err(FolderRefusal::Query);
        }
        let path = address.path();
        let folder = match path.strip_suffix(index) {
            Some(folder) if folder.ends_with('/') => folder.to_owned(),
            _ if path.ends_with('/') => path.to_owned(),
            _ => format!("{path}/"),
        };
        address.set_path(&folder);
        Ok(WebFolder { address })
    }

    /// The address of the file at `path` in the folder, its steps divided by `/`; none where the
    /// path leads out of the folder or to the folder itself.
    #[must_use]
    pub fn file(&self, path: &str) -> Option<String> {
        let mut address = self.address.clone();
        {
            let mut steps = address.path_segments_mut().ok()?;
            steps.pop_if_empty();
            for step in path.split('/') {
                if !is_inner_step(step) {
                    return None;
                }
                steps.push(step);
            }
        }
        let inside = self.holds(&address);
        inside.then(|| address.into())
    }

    /// Where a request of `from` goes on when its server sends it to `to`; none where that is
    /// outside the folder.
    #[must_use]
    pub fn sent_on(&self, from: &str, to: &str) -> Option<String> {
        let next = Url::parse(from).ok()?.join(to).ok()?;
        self.holds(&next).then(|| next.into())
    }

    /// Whether `address` lies in the folder: the same server and port, asked the same way, and a
    /// path under the folder's.
    fn holds(&self, address: &Url) -> bool {
        let inside = address.path().strip_prefix(self.address.path());
        let mut steps = inside.unwrap_or_default().split('/');
        address.origin() == self.address.origin()
            && address.username().is_empty()
            && address.password().is_none()
            && inside.is_some_and(|rest| !rest.is_empty())
            && steps.all(|step| step.is_empty() || is_inner_step(step))
    }

    /// Whether it is read over `http`, which serves this machine alone: anyone between the app
    /// and another machine could read and change what is sent.
    pub(crate) fn is_of_this_machine(&self) -> bool {
        self.address.scheme() == "http"
    }

    /// The server's name, with its port where it is not the usual one.
    #[must_use]
    pub fn server(&self) -> String {
        let host = self.address.host_str().unwrap_or_default();
        match self.address.port() {
            Some(port) => format!("{host}:{port}"),
            None => host.to_owned(),
        }
    }
}

impl fmt::Display for WebFolder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.address.fmt(f)
    }
}

/// What servers and systems read some characters of a path from: a sign of its own, or its
/// number once or more often encoded.
const READ_AS: [(&str, &str); 6] = [
    ("%25", "%"),
    ("%2e", "."),
    ("%2f", "/"),
    ("%5c", "\\"),
    ("%3b", ";"),
    ("%20", " "),
];

/// Whether `step`, one step of a path between its `/`, names something inside the folder before
/// it for every server and system that reads it: none takes it for the folder itself, for one
/// above it, or for several steps, however its dots and dividers are written.
#[must_use]
pub fn is_inner_step(step: &str) -> bool {
    let mut read = step.to_ascii_lowercase();
    loop {
        // Some servers read a step up to `;`, and Windows without the dots and spaces at its end.
        let name = read.split(';').next().unwrap_or_default();
        if read.contains(['/', '\\']) || name.trim_end_matches(['.', ' ']).is_empty() {
            return false;
        }
        let as_read = READ_AS.iter().fold(read.clone(), |read, (written, sign)| {
            read.replace(written, sign)
        });
        // Each reading is shorter than the one before.
        if as_read == read {
            return true;
        }
        read = as_read;
    }
}

/// Whether what `address` answers comes from the server it names: `https`, or `http` of this
/// machine, which no other can answer.
fn is_secure(address: &Url) -> bool {
    let here = match address.host() {
        Some(Host::Domain(name)) => name == "localhost",
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    };
    address.scheme() == "https" || (address.scheme() == "http" && here)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(address: &str) -> WebFolder {
        WebFolder::new(address, "list.json").expect("a folder")
    }

    #[test]
    fn a_folder_is_named_by_its_address_or_by_that_of_its_index() {
        for address in [
            "https://kits.example.com/team",
            " https://kits.example.com/team/ ",
            "https://kits.example.com/team/list.json",
            "https://kits.example.com:443/team",
        ] {
            assert_eq!(
                folder(address).to_string(),
                "https://kits.example.com/team/"
            );
        }
        // A name that only ends as the index does is a folder's own.
        let own = folder("https://kits.example.com/my-list.json");
        assert_eq!(own.to_string(), "https://kits.example.com/my-list.json/");
        assert_eq!(
            folder("https://example.com:8443/a").server(),
            "example.com:8443"
        );
    }

    #[test]
    fn an_address_that_is_no_safe_folder_is_refused_with_why() {
        for (address, why) in [
            ("kits", FolderRefusal::Unreadable),
            ("mailto:a@example.com", FolderRefusal::Unreadable),
            ("http://kits.example.com/", FolderRefusal::NotSecure),
            ("ftp://kits.example.com/", FolderRefusal::NotSecure),
            ("http://localhost.example.com/", FolderRefusal::NotSecure),
            ("https://me@kits.example.com/", FolderRefusal::Credentials),
            (
                "https://:word@kits.example.com/",
                FolderRefusal::Credentials,
            ),
            ("https://kits.example.com/?of=team", FolderRefusal::Query),
            ("https://kits.example.com/#team", FolderRefusal::Query),
        ] {
            assert_eq!(WebFolder::new(address, "list.json"), Err(why), "{address}");
        }
        for here in [
            "http://localhost:8000/",
            "http://127.0.0.1/",
            "http://[::1]:9/",
        ] {
            assert!(WebFolder::new(here, "list.json").is_ok(), "{here}");
        }
    }

    #[test]
    fn a_file_stands_under_its_folder_and_nowhere_else() {
        let folder = folder("https://kits.example.com/team");
        assert_eq!(
            folder.file("harbor/kit.json").as_deref(),
            Some("https://kits.example.com/team/harbor/kit.json")
        );
        assert_eq!(
            folder.file("harbor/a b?c").as_deref(),
            Some("https://kits.example.com/team/harbor/a%20b%3Fc")
        );
        for out in [
            "",
            "/kit.json",
            "../kit.json",
            "harbor/../../x",
            "a//b",
            "..%2Fkit.json",
            "..\\kit.json",
        ] {
            assert_eq!(folder.file(out), None, "{out}");
        }
    }

    #[test]
    fn a_step_read_as_another_place_in_any_way_is_none_inside_its_folder() {
        for inner in [
            "kit.json",
            ".hidden",
            "a..b",
            "100%.png",
            "v1.2",
            "%ea%b0%80",
        ] {
            assert!(is_inner_step(inner), "{inner}");
        }
        for outer in [
            "",
            ".",
            "..",
            "...",
            ".. ",
            "..;a",
            "a/b",
            "..\\x",
            "%2e%2E",
            "..%2Fx",
            "..%2fx",
            "..%5Cx",
            "a%2F..%2F..%2Fx",
            "..%252Fx",
            "%25252e%25252e",
            "..%3Ba",
            "..%20",
        ] {
            assert!(!is_inner_step(outer), "{outer}");
        }
    }

    #[test]
    fn a_request_is_sent_on_inside_the_folder_alone() {
        let folder = folder("https://kits.example.com/team");
        let from = "https://kits.example.com/team/harbor/kit.json";
        for (to, next) in [
            (
                "master.tsx",
                Some("https://kits.example.com/team/harbor/master.tsx"),
            ),
            (
                "/team/2/kit.json",
                Some("https://kits.example.com/team/2/kit.json"),
            ),
            ("/other/kit.json", None),
            ("../../kit.json", None),
            ("/team/%2E%2E/kit.json", None),
            ("/team/..%2Fkit.json", None),
            ("/team/..%5Ckit.json", None),
            ("/team/..%252Fkit.json", None),
            ("/team/..;/kit.json", None),
            ("http://kits.example.com/team/kit.json", None),
            ("https://kits.example.com:8443/team/kit.json", None),
            ("https://me@kits.example.com/team/kit.json", None),
            ("https://elsewhere.example.com/team/kit.json", None),
        ] {
            assert_eq!(folder.sent_on(from, to).as_deref(), next, "{to}");
        }
    }
}
