//! What the CLI and the REST API's server both know about the dashboard server: the dashboard page, embedded in the binary, with the version and build tags at its top; the
//! server's record and log in the user's atm folder; how to ask a server who it is; and the page's
//! Content-Security-Policy.

use std::path::Path;

use crate::ServerIdentity;
use crate::sha256::{base64, sha256, sha256_hex};

/// The dashboard (`dashboard/dist/tasks-dashboard.html`, built from `dashboard/` before atm, never committed: T-477),
/// embedded when atm is built: the server serves it from memory, and `atm service --refresh` compares its build with
/// the running server's.
pub static PAGE: &[u8] = include_bytes!("../../../dashboard/dist/tasks-dashboard.html");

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
/// The `CompMD` runtime's folder under the server's assets.
pub const COMPMD_ASSETS: &str = "/assets/compmd/";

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

/// Ask the atm server on this port (on localhost) who it is: none if nothing, or not an atm server, answers in
/// `timeout`. On `127.0.0.1` only: an atm server always listens there (its `[::1]` listener only keeps that address
/// from anyone else), and each address tried costs the whole timeout on a port nothing listens on where connecting
/// to it isn't refused at once (Windows tries again for about two seconds: ATM-482).
#[must_use]
pub fn whoami(port: u16, timeout: std::time::Duration) -> Option<ServerIdentity> {
    use std::io::{Read, Write};
    use std::net::{Ipv4Addr, SocketAddr, TcpStream};
    let mut stream =
        TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), timeout).ok()?;
    stream.set_read_timeout(Some(timeout)).ok()?;
    stream.set_write_timeout(Some(timeout)).ok()?;
    write!(
        stream,
        "GET {WHOAMI} HTTP/1.0\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    let mut response = Vec::new();
    stream.take(1 << 20).read_to_end(&mut response).ok()?;
    identity_answered(response, port)
}

/// The server's identity from its whoami answer (`response`, the HTTP response whole): none unless it is text, a 200,
/// and an atm server's identity.
fn identity_answered(response: Vec<u8>, port: u16) -> Option<ServerIdentity> {
    let text = String::from_utf8(response).ok()?;
    let (head, body) = text.split_once("\r\n\r\n")?;
    if head.split(' ').nth(1).is_none_or(|code| code != "200") {
        return None;
    }
    ServerIdentity::parse(body, port)
}

/// Where `needle` starts in `haystack` at or after `from`, ASCII case ignored.
fn find_ignoring_case(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    (from..=haystack.len().checked_sub(needle.len())?)
        .find(|&i| haystack[i..i + needle.len()].eq_ignore_ascii_case(needle))
}

/// The page's inline scripts (those without `src=`), as `<script …>body</script>` finds them.
fn inline_scripts(page: &[u8]) -> Vec<&[u8]> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(start) = find_ignoring_case(page, b"<script", at) {
        let after = start + b"<script".len();
        // `\b`: the tag's name ends there
        if page
            .get(after)
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
        {
            at = after;
            continue;
        }
        let Some(close) = page[after..].iter().position(|c| *c == b'>') else {
            break;
        };
        let attrs = &page[after..after + close];
        let body_start = after + close + 1;
        let Some(end) = find_ignoring_case(page, b"</script>", body_start) else {
            break;
        };
        if !attrs.windows(4).any(|w| w == b"src=") {
            found.push(&page[body_start..end]);
        }
        at = end + b"</script>".len();
    }
    found
}

/// The hashes of the page's inline scripts, as a CSP names them (`'sha256-…'`).
#[must_use]
pub fn script_hashes(page: &[u8]) -> Vec<String> {
    inline_scripts(page)
        .into_iter()
        .map(|body| format!("'sha256-{}'", base64(&sha256(body))))
        .collect()
}

/// The dashboard's Content-Security-Policy for the page served at `origin` (`http://localhost:<port>`, from the
/// checked Host header): only its own inline scripts run (by `hashes`), and the `CompMD` runtime from the server's asset
/// folder, which may compile `WebAssembly`; its only frames are the `CompMD` sandbox's frames from there, it talks only to
/// this server, and no page may frame it (docs/security-architecture.md I12–I13; `dashboard/tests/e2e/csp.mjs`
/// builds the same policy). A document's images load from wherever they are, the web's and the `blob:` URLs `CompMD`
/// shows the images it fetches as (ATM-896): `CompMD`'s image gate, not this policy, decides which show.
#[must_use]
pub fn page_csp(hashes: &[String], origin: &str) -> String {
    let assets = format!("{origin}{COMPMD_ASSETS}");
    let mut scripts = hashes.to_vec();
    scripts.push("'wasm-unsafe-eval'".into());
    scripts.push(assets.clone());
    [
        "default-src 'none'".to_string(),
        format!("script-src {}", scripts.join(" ")),
        format!("frame-src {assets}"),
        "style-src 'unsafe-inline'".into(),
        "img-src 'self' data: blob: https: http:".into(),
        "connect-src 'self'".into(),
        "base-uri 'none'".into(),
        "form-action 'none'".into(),
        "frame-ancestors 'none'".into(),
    ]
    .join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_embedded_page_has_its_tags_and_scripts() {
        let (version, build) = page_tags(PAGE);
        assert!(!version.is_empty() && !build.is_empty());
        assert_ne!(script_hashes(PAGE).len(), 0);
    }

    #[test]
    fn inline_scripts_are_found_and_those_with_a_source_skipped() {
        let page = b"<SCRIPT>a()</script><scripts></scripts><script src=x.js></script><script type=module>b</SCRIPT>";
        assert_eq!(inline_scripts(page), [&b"a()"[..], &b"b"[..]]);
        // A tag never closed, or a script never ended: what came before it
        assert_eq!(inline_scripts(b"<script>a</script><script"), [&b"a"[..]]);
        assert_eq!(inline_scripts(b"<script>a</script><script>b"), [&b"a"[..]]);
        let policy = page_csp(&script_hashes(b"<script></script>"), "http://localhost:1");
        assert!(policy.starts_with(
            "default-src 'none'; script-src 'sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=' 'wasm-unsafe-eval' \
             http://localhost:1/assets/compmd/; frame-src http://localhost:1/assets/compmd/;"
        ));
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

    #[test]
    fn versions_compare_as_numbers() {
        assert!(parse_version("0.10.0") > parse_version("0.9.9"));
        assert_eq!(parse_version("1.x"), [1, 0]);
    }
}
