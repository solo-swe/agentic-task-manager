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

/// `CompMD`'s part of the page's policy (ATM-1029), which the dashboard's build wrote beside the page
/// (`dashboard/build/compmd-csp.ts`): what `CompMD`'s `cspFor` says a host page must allow for the bundle atm serves.
pub static COMPMD_POLICY: &str = include_str!("../../../dashboard/dist/compmd-csp.json");

/// The page's origin in [`CompmdPolicy::server`]'s sources, replaced by the one the browser uses.
const ORIGIN: &str = "{origin}";

/// atm's own part of the page's policy: only its own inline scripts run (by hash, added to `script-src`), with the
/// `CompMD` runtime (`compmd.js`, which may compile `WebAssembly`), and no page may frame it (docs/security-architecture.md
/// I12–I13). A document's images and data load from wherever they are, the web's and the `blob:` URLs `CompMD` shows
/// the images it fetches as (ATM-896, ATM-1101): `CompMD`'s gate, which asks the reader once for each origin, not this
/// policy, decides which load. Its frames are `CompMD`'s alone, as [`CompmdPolicy`] has them.
const OWN_POLICY: [(&str, &str); 8] = [
    ("default-src", "'none'"),
    ("script-src", "'wasm-unsafe-eval'"),
    ("style-src", "'unsafe-inline'"),
    ("img-src", "'self' data: blob: https: http:"),
    ("connect-src", "'self' https: http:"),
    ("base-uri", "'none'"),
    ("form-action", "'none'"),
    ("frame-ancestors", "'none'"),
];

/// `CompMD`'s sources for each host, by its `cspFor`, for the bundle of `version`, whose runtime the page loads
/// (`dashboard/dist/compmd-csp.json`). Only atm serve's are read here; the app's build reads the app's.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct CompmdPolicy {
    /// The `CompMD` version the bundle and the page's runtime are.
    pub version: String,
    /// Directive → sources for atm serve's page, its origin written `{origin}`.
    pub server: std::collections::BTreeMap<String, Vec<String>>,
}

impl CompmdPolicy {
    /// The policy atm was built with. A build output that doesn't read as one reads as none: the page then has no
    /// `CompMD` frames, and says Markdown can't be formatted.
    #[must_use]
    pub fn embedded() -> &'static Self {
        static EMBEDDED: std::sync::LazyLock<CompmdPolicy> =
            std::sync::LazyLock::new(|| serde_json::from_str(COMPMD_POLICY).unwrap_or_default());
        &EMBEDDED
    }
}

/// The dashboard's Content-Security-Policy for the page served at `origin` (`http://localhost:<port>`, from the
/// checked Host header): atm's own part (`OWN_POLICY`), its inline scripts by `hashes` and the `CompMD` runtime from
/// the server's asset folder, and `CompMD`'s part, as atm was built with it (`dashboard/tests/e2e/csp.mjs` builds the
/// same policy).
#[must_use]
pub fn page_csp(hashes: &[String], origin: &str) -> String {
    page_csp_with(hashes, origin, CompmdPolicy::embedded())
}

/// [`page_csp`] with `compmd` as `CompMD`'s part: each of its sources a directive of atm's lacks is added after atm's,
/// a directive atm has none of after atm's directives.
fn page_csp_with(hashes: &[String], origin: &str, compmd: &CompmdPolicy) -> String {
    let runtime = format!("{origin}{COMPMD_ASSETS}{}/compmd.js", compmd.version);
    let mut policy: Vec<(String, Vec<String>)> = OWN_POLICY
        .iter()
        .map(|(directive, sources)| {
            let mut list: Vec<String> = sources.split(' ').map(str::to_owned).collect();
            if *directive == "script-src" {
                list.splice(0..0, hashes.iter().cloned());
                list.push(runtime.clone());
            }
            ((*directive).to_owned(), list)
        })
        .collect();
    for (directive, sources) in &compmd.server {
        let at = policy
            .iter()
            .position(|(own, _)| own == directive)
            .unwrap_or_else(|| {
                policy.push((directive.clone(), Vec::new()));
                policy.len() - 1
            });
        for source in sources {
            let source = source.replace(ORIGIN, origin);
            if !policy[at].1.contains(&source) {
                policy[at].1.push(source);
            }
        }
    }
    policy
        .iter()
        .map(|(directive, sources)| format!("{directive} {}", sources.join(" ")))
        .collect::<Vec<_>>()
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
        let policy = page_csp_with(
            &script_hashes(b"<script></script>"),
            "http://localhost:1",
            &CompmdPolicy::default(),
        );
        assert!(policy.starts_with(
            "default-src 'none'; script-src 'sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=' 'wasm-unsafe-eval' \
             http://localhost:1/assets/compmd//compmd.js;"
        ));
    }

    /// `CompMD`'s part as its `cspFor` gives it for atm serve's bundle (`dashboard/build/compmd-csp.ts`)
    fn compmd_policy(server: &[(&str, &[&str])]) -> CompmdPolicy {
        CompmdPolicy {
            version: "1.0.0".into(),
            server: server
                .iter()
                .map(|(directive, sources)| {
                    let sources = sources.iter().map(|s| (*s).to_owned()).collect();
                    ((*directive).to_owned(), sources)
                })
                .collect(),
        }
    }

    const BUNDLE: &str = "{origin}/assets/compmd/1.0.0/compmd/";

    /// The page's policy is atm's own, with each of `CompMD`'s sources on the page's own origin added once
    #[test]
    fn the_page_policy_is_atms_own_with_compmds_sources_on_its_origin() {
        let frames = format!("{BUNDLE}frames/");
        let registry = format!("{BUNDLE}registry/");
        let compmd = compmd_policy(&[
            ("frame-src", &[BUNDLE]),
            ("script-src", &[&frames, "'wasm-unsafe-eval'"]),
            ("connect-src", &[&frames, &registry]),
            ("frame-ancestors", &["'none'"]),
        ]);
        let hashes = ["'sha256-a='".to_owned()];
        for origin in ["http://localhost:8765", "http://127.0.0.1:8770"] {
            let bundle = format!("{origin}/assets/compmd/1.0.0/compmd/");
            assert_eq!(
                page_csp_with(&hashes, origin, &compmd),
                format!(
                    "default-src 'none'; script-src 'sha256-a=' 'wasm-unsafe-eval' \
                     {origin}/assets/compmd/1.0.0/compmd.js {bundle}frames/; style-src 'unsafe-inline'; \
                     img-src 'self' data: blob: https: http:; connect-src 'self' https: http: {bundle}frames/ \
                     {bundle}registry/; \
                     base-uri 'none'; form-action 'none'; frame-ancestors 'none'; frame-src {bundle}"
                )
            );
        }
    }

    /// A `CompMD` that asks for more (a directive atm has none of) gets it; one that asks for less (no registry proxy)
    /// gets no more than it asks for, and atm's own part stays
    #[test]
    fn the_page_policy_follows_what_compmd_asks_for() {
        let more = compmd_policy(&[("frame-src", &[BUNDLE]), ("worker-src", &[BUNDLE])]);
        let policy = page_csp_with(&[], "http://localhost:1", &more);
        let bundle = "http://localhost:1/assets/compmd/1.0.0/compmd/";
        assert!(
            policy.ends_with(&format!("frame-src {bundle}; worker-src {bundle}")),
            "{policy}"
        );
        let less = compmd_policy(&[("connect-src", &[&format!("{BUNDLE}frames/")])]);
        let policy = page_csp_with(&[], "http://localhost:1", &less);
        assert!(
            policy.contains(&format!("connect-src 'self' https: http: {bundle}frames/;")),
            "{policy}"
        );
        assert!(
            !policy.contains("registry") && !policy.contains("frame-src"),
            "{policy}"
        );
    }

    /// The policy atm is built with reads as `CompMD`'s, and its frames are the bundle's alone
    #[test]
    fn the_embedded_compmd_policy_is_read() {
        let embedded = CompmdPolicy::embedded();
        assert_ne!(embedded.version, "");
        let bundle = format!("{ORIGIN}{COMPMD_ASSETS}{}/compmd/", embedded.version);
        assert_eq!(embedded.server["frame-src"], [bundle]);
    }

    /// A policy file that doesn't read as one reads as none
    #[test]
    fn a_malformed_compmd_policy_reads_as_none() {
        for text in ["", "[]", r#"{"version": 1}"#] {
            let policy: CompmdPolicy = serde_json::from_str(text).unwrap_or_default();
            assert!(
                policy.version.is_empty() && policy.server.is_empty(),
                "{text}"
            );
        }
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
