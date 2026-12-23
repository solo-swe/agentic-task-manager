use atm_common::dashboard::page_tags;

use super::*;

#[test]
fn the_embedded_page_has_its_tags_and_scripts() {
    let (version, build) = page_tags(PAGE);
    assert!(!version.is_empty() && !build.is_empty());
    assert_ne!(script_hashes(PAGE).len(), 0);
}

#[test]
fn inline_scripts_are_found_and_those_with_a_source_skipped() {
    let page =
        b"<SCRIPT>a()</script><scripts></scripts><script src=x.js></script><script type=module>b</SCRIPT>";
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
