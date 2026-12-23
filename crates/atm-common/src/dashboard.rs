//! What the CLI and the REST API's server both know about the dashboard server: the server's record and log in the
//! user's atm folder, how to ask a server who it is, and the version and build tags at a page's top. The page itself is
//! embedded by atm-api (`dashboard_page`): atm-common is built before the dashboard, which imports types from the
//! crates up to atm-lib (ATM-1195).

use std::path::Path;

use crate::ServerIdentity;
use crate::sha256::sha256_hex;

/// In the user's atm folder: the running server's `{pid, port, version, build, plugin_root, home, started_at}`.
pub const SERVER_RECORD: &str = "server.json";
/// In the user's atm folder: what the server prints.
pub const SERVER_LOG: &str = "server.log";
/// The port the server tries first.
pub const DEFAULT_PORT: u16 = 8765;
/// How many ports from the first one `atm service status` and `stop` look at for a server the record doesn't name.
pub const SCAN_PORTS: u16 = 20;
/// The path an atm server answers who it is on.
pub const WHOAMI: &str = "/__atm/whoami";
/// The tags sit at the top of the page; this much of it finds them.
const HEAD_BYTES: usize = 16384;

/// A short ID of an atm folder: its real path as atm shows it (with `/`, on Windows too), hashed. The server gives it
/// in whoami and its record, so the CLI can tell its own folder's servers from another folder's without the path
/// going over HTTP.
#[must_use]
pub fn home_id(home: &Path) -> String {
    use crate::pathtext::PathText;
    let real = crate::pathtext::canonical(home).unwrap_or_else(|_| home.to_path_buf());
    sha256_hex(real.shown().as_bytes())[..16].to_string()
}

/// The `content` of the `<meta name="…">` tag in `head`, "" without one.
fn meta_tag(head: &str, name: &str) -> String {
    let marker = format!("<meta name=\"{name}\" content=\"");
    head.find(&marker)
        .map(|at| &head[at + marker.len()..])
        .and_then(|rest| rest.split_once('"').map(|(value, _)| value.to_string()))
        .unwrap_or_default()
}

/// (version, build ID) from the start of a dashboard page, "" for a missing tag.
#[must_use]
pub fn page_tags(page: &[u8]) -> (String, String) {
    let head = String::from_utf8_lossy(&page[..page.len().min(HEAD_BYTES)]);
    (
        meta_tag(&head, "atm-dashboard-version"),
        meta_tag(&head, "atm-dashboard-build"),
    )
}

/// A version as numbers, to compare: `0.32.1` is `[0, 32, 1]`, a part without digits 0.
#[must_use]
pub fn parse_version(text: &str) -> Vec<u64> {
    text.split('.')
        .map(|part| {
            let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().unwrap_or(0)
        })
        .collect()
}

/// What atm asks the server on local `port` to learn who it is (ATM-954: the system's processes send it, atm-fs's
/// `processes/whoami.rs`, and read the answer with [`identity_answered`]).
#[must_use]
pub fn whoami_request(port: u16) -> String {
    format!("GET {WHOAMI} HTTP/1.0\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n")
}

/// The server's identity from its whoami answer (`response`, the HTTP response whole, as it answered on `port`): none
/// unless it is text, a 200, and an atm server's identity.
#[must_use]
pub fn identity_answered(response: Vec<u8>, port: u16) -> Option<ServerIdentity> {
    let text = String::from_utf8(response).ok()?;
    let (head, body) = text.split_once("\r\n\r\n")?;
    if head.split(' ').nth(1).is_none_or(|code| code != "200") {
        return None;
    }
    ServerIdentity::parse(body, port)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pages_tags_are_read_from_its_top() {
        let page = br#"<html><head><meta name="atm-dashboard-version" content="0.52.0"><meta name="atm-dashboard-build" content="b7"></head>"#;
        assert_eq!(page_tags(page), ("0.52.0".into(), "b7".into()));
        assert_eq!(page_tags(b"<html></html>"), (String::new(), String::new()));
        let mut late = vec![b' '; HEAD_BYTES];
        late.extend_from_slice(br#"<meta name="atm-dashboard-version" content="1">"#);
        assert_eq!(page_tags(&late).0, "", "past the top, a tag isn't read");
    }

    /// Whoami's answer is an identity only as text, a 200, with an atm server's body
    #[test]
    fn whoamis_answer_is_an_identity_only_from_an_atm_server_answering_200() {
        let body = r#"{"atm": true, "pid": 7, "port": 7781}"#;
        let answer = |head: &str, body: &str| format!("{head}\r\n\r\n{body}").into_bytes();
        let identity = identity_answered(answer("HTTP/1.0 200 OK", body), 1).unwrap();
        assert_eq!((identity.pid, identity.port), (7, 7781));
        for not_one in [
            answer("HTTP/1.0 404 Not Found", body),
            answer("HTTP/1.0", body),
            b"HTTP/1.0 200 OK".to_vec(),
            answer("HTTP/1.0 200 OK", r#"{"atm": false, "pid": 7}"#),
            vec![0xff, 0xfe],
        ] {
            assert!(identity_answered(not_one, 1).is_none());
        }
    }

    /// Whoami is asked with a plain HTTP/1.0 GET of its route, naming the local port, the connection closed after
    #[test]
    fn whoami_is_asked_of_localhost_on_its_port() {
        assert_eq!(
            whoami_request(7781),
            "GET /__atm/whoami HTTP/1.0\r\nHost: localhost:7781\r\nConnection: close\r\n\r\n"
        );
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(parse_version("0.10.0") > parse_version("0.9.9"));
        assert_eq!(parse_version("1.x"), [1, 0]);
    }
}
