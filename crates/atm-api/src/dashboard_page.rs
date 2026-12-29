use atm_common::sha256::{base64, sha256};

/// The dashboard (`dashboard/dist/tasks-dashboard.html`, built from `dashboard/` before atm-api, never committed:
/// T-477), embedded when atm is built: the server serves it from memory, and `atm service --refresh` compares its
/// build with the running server's.
pub static PAGE: &[u8] = include_bytes!("../../../dashboard/dist/tasks-dashboard.html");

/// The `CompMD` runtime's folder under the server's assets.
pub const COMPMD_ASSETS: &str = "/assets/compmd/";

fn find_ignoring_case(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    (from..=haystack.len().checked_sub(needle.len())?)
        .find(|&i| haystack[i..i + needle.len()].eq_ignore_ascii_case(needle))
}

fn inline_scripts(page: &[u8]) -> Vec<&[u8]> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(start) = find_ignoring_case(page, b"<script", at) {
        let after = start + b"<script".len();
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

const ORIGIN: &str = "{origin}";

const OWN_POLICY: [(&str, &str); 9] = [
    ("default-src", "'none'"),
    ("script-src", "'wasm-unsafe-eval'"),
    ("style-src", "'unsafe-inline'"),
    ("img-src", "'self' data: blob: https: http:"),
    ("font-src", "data:"),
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
mod tests;
