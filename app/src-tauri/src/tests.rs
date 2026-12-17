//! The app's own unit tests: its name and identifier, its plugins (on Tauri's mock runtime), its capability and its
//! window's policy, from the files compiled in. What reads or writes the disk (the bindings, the built dashboard, the
//! lockfile) is in `integration_tests`.

use super::*;
use serde_json::{Value, json};

mod ipc;
mod lifecycle;

/// I25 (T-461): the main window's capability allows exactly the app's own commands (the manifest in build.rs), one
/// permission each, and no core or plugin API
#[test]
fn the_capability_allows_exactly_the_apps_commands() {
    let build = include_str!("../build.rs");
    let list = build
        .split_once("const COMMANDS: &[&str] = &[")
        .and_then(|(_, rest)| rest.split_once("];"))
        .map(|(list, _)| list)
        .expect("build.rs's command list");
    let mut commands: Vec<String> = list
        .split(',')
        .map(|c| c.trim().trim_matches('"').to_string())
        .filter(|c| !c.is_empty())
        .collect();
    commands.sort();
    let capability: Value = serde_json::from_str(include_str!("../capabilities/main.json"))
        .expect("capabilities/main.json");
    // The main window and the ones the app opens (T-511), nothing else
    assert_eq!(capability["windows"], json!(["main", "window-*"]));
    let mut allowed: Vec<String> = capability["permissions"]
        .as_array()
        .expect("permissions")
        .iter()
        .map(|p| p.as_str().expect("a permission").to_string())
        .collect();
    allowed.sort();
    let expected: Vec<String> = commands
        .iter()
        .map(|c| format!("allow-{}", c.replace('_', "-")))
        .collect();
    assert_eq!(allowed, expected);
    assert!(
        capability.get("remote").is_none(),
        "no remote URL may call commands"
    );
}

/// atm's own `CompMD` build on its `atm:` scheme (T-503), in both forms (macOS and Linux's, Windows'): the page fetches
/// its `WebAssembly` from it, and loads `compmd.js` from it by its exact path ([`atm_runtime`])
const ATM_COMPMD: &str = "atm://localhost/assets/compmd/ http://atm.localhost/assets/compmd/";

/// atm's `CompMD` runtime by its exact path, in both forms, for the version the policy file was built for
fn atm_runtime(version: &str) -> Vec<String> {
    ["atm://localhost", "http://atm.localhost"]
        .iter()
        .map(|origin| format!("{origin}/assets/compmd/{version}/compmd.js"))
        .collect()
}
/// `CompMD`'s frames' origins in the app (ADR-004): its plugin's scheme, in both forms
const COMPMD_ORIGINS: [&str; 2] = ["compmd://localhost/", "http://compmd.localhost/"];

/// A policy as directive → sources
fn directives(policy: &str) -> std::collections::BTreeMap<String, Vec<String>> {
    policy
        .split(';')
        .filter_map(|part| {
            let mut words = part.split_whitespace().map(str::to_owned);
            Some((words.next()?, words.collect()))
        })
        .collect()
}

/// The policy the app was built with: `tauri.conf.json`'s, atm's own, with `CompMD`'s part, which build.rs adds
fn built_policy(dev: bool) -> std::collections::BTreeMap<String, Vec<String>> {
    let context = context::<tauri::test::MockRuntime>();
    let security = &context.config().app.security;
    let csp = if dev {
        &security.dev_csp
    } else {
        &security.csp
    };
    directives(&csp.as_ref().expect("a policy").to_string())
}

/// The registries `compmd.config.json` names, as CSP sources: the app's page fetches a document's packs from them
/// directly (ATM-1070: `@compmd/registry` refuses its proxy on `compmd:`, another origin than the page's)
fn compmd_registries() -> String {
    let config: Value = serde_json::from_str(include_str!("../../../dashboard/compmd.config.json"))
        .expect("compmd.config.json");
    config["registries"]
        .as_object()
        .expect("the registries")
        .values()
        .map(|url| url.as_str().expect("a registry's URL"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// I26 (T-461): the window's CSP is the dashboard server's (I13): no remote, inline or evaluated script, frames only
/// `CompMD`'s, images the app's own, `data:` and a document's from the web, connections to Tauri's IPC, `CompMD`'s
/// files and a document's data from the web (`CompMD`'s gate decides which images and data load, ATM-1101); no global
/// Tauri object
#[test]
fn the_windows_csp_is_strict() {
    let conf: Value =
        serde_json::from_str(include_str!("../tauri.conf.json")).expect("tauri.conf.json");
    let csp = &conf["app"]["security"]["csp"];
    // atm's own part: scripts may compile WebAssembly, and build.rs adds atm's runtime by its exact path (ADR-004);
    // never blob:, data: (CVE-2026-95626: they cancel Tauri's nonces) or 'self' (every file of the app's own protocol)
    assert_eq!(csp["default-src"], json!("'none'"));
    assert_eq!(csp["script-src"], json!("'wasm-unsafe-eval'"));
    // As atm serve's page (atm-common's page_csp)
    assert_eq!(csp["img-src"], json!("'self' data: blob: https: http:"));
    // Tauri's IPC, CompMD fetching its WebAssembly, the registries a document's packs come from, and a document's data
    // from the web, as atm serve's page (ATM-1101)
    assert_eq!(
        csp["connect-src"],
        json!(format!(
            "ipc: http://ipc.localhost {ATM_COMPMD} {} https: http:",
            compmd_registries()
        ))
    );
    // Its frames are CompMD's alone (ATM-1029)
    assert!(csp.get("frame-src").is_none());
    // Back (T-503): CompMD's frames come from its own scheme, so the window's policy no longer reaches them
    assert_eq!(csp["frame-ancestors"], json!("'none'"));
    assert_eq!(csp["form-action"], json!("'none'"));
    // The policy built: atm's own with its runtime by its exact path, then what CompMD's cspFor asks for the app's two
    // origins (ATM-1029), each source a directive lacks after its own
    let compmd: Value =
        serde_json::from_str(include_str!("../../../dashboard/dist/compmd-csp.json"))
            .expect("the dashboard's dist/compmd-csp.json");
    let built = built_policy(false);
    let mut expected = directives(
        &csp.as_object()
            .expect("the csp")
            .iter()
            .map(|(directive, sources)| {
                format!("{directive} {}", sources.as_str().expect("sources"))
            })
            .collect::<Vec<_>>()
            .join("; "),
    );
    let version = compmd["version"].as_str().expect("the CompMD version");
    expected
        .get_mut("script-src")
        .expect("script-src")
        .extend(atm_runtime(version));
    for (directive, sources) in compmd["app"].as_object().expect("the app's sources") {
        let list = expected.entry(directive.clone()).or_default();
        for source in sources.as_array().expect("a list") {
            let source = source.as_str().expect("a source").to_owned();
            if !list.contains(&source) {
                list.push(source);
            }
        }
    }
    assert_eq!(built, expected);
    // Whatever CompMD asks, the policy built stays strict: frames only CompMD's origins, scripts never inline,
    // evaluated, 'self', blob:, data: or a whole scheme, and never the registry proxy, whose packs are only fetched
    assert_ne!(built["frame-src"].len(), 0);
    for frame in &built["frame-src"] {
        assert!(
            COMPMD_ORIGINS.iter().any(|o| frame.starts_with(o)),
            "frame-src {frame}"
        );
    }
    for script in &built["script-src"] {
        assert!(
            ![
                "'unsafe-inline'",
                "'unsafe-eval'",
                "'self'",
                "blob:",
                "data:",
                "http:",
                "https:",
                "*"
            ]
            .contains(&script.as_str())
                && !script.contains("registry"),
            "script-src {script}"
        );
    }
    assert_eq!(built["frame-ancestors"], ["'none'"]);
    // The page's freeze is the app's own, the top frame only (ATM-1016): Tauri's would reach CompMD's frames on
    // Windows, where it stops Mermaid drawing
    assert_eq!(conf["app"]["security"]["freezePrototype"], json!(false));
    assert!(
        crate::freeze::SCRIPT
            .contains("if (window.top === window) Object.freeze(Object.prototype);")
    );
    assert_eq!(conf["app"]["withGlobalTauri"], json!(false));
    // Tauri leaves style-src as written: its nonce there makes the browser ignore 'unsafe-inline' (T-502)
    assert_eq!(
        conf["app"]["security"]["dangerousDisableAssetCspModification"],
        json!(["style-src"])
    );
    // Every debug build (`cargo run`, `cargo tauri dev`) uses devCsp (T-502): this policy, plus the live-reload
    // socket of the CLI's own server, which `cargo tauri dev` serves the page from; CompMD's origin is the same in
    // every build (its plugin is in the app)
    let dev = built_policy(true);
    for (directive, sources) in &built {
        let mut expected = sources.clone();
        if directive == "connect-src" {
            // atm's own sources come first, CompMD's after them
            let own = csp["connect-src"]
                .as_str()
                .expect("connect-src")
                .split(' ')
                .count();
            expected.insert(own, "ws://127.0.0.1:1430/__tauri_cli".to_owned());
        }
        assert_eq!(dev[directive], expected, "devCsp {directive}");
    }
    assert_eq!(dev.len(), built.len(), "devCsp has the same directives");
}

/// The app starts with its plugins and its configuration (T-483: the updater refused a `tauri.conf.json` with no
/// `plugins.updater`, so the app stopped as it started, which no test built with the plugins saw)
#[test]
fn the_app_starts_with_its_plugins() {
    with_plugins(tauri::test::mock_builder())
        .build(context())
        .expect("the app with its plugins");
}

/// The state folder is named by atm-common's identifier, and the app's must be the same (ADR-003 §2)
#[test]
fn the_apps_identifier_is_atms() {
    let conf: serde_json::Value =
        serde_json::from_str(include_str!("../tauri.conf.json")).expect("tauri.conf.json");
    assert_eq!(conf["identifier"], atm_common::home::APP_ID);
}

/// `productName` is the app's name: Tauri writes macOS's `CFBundleName` from it (the menu bar's, dev builds too:
/// T-536), and it names the bundle's file, `Agentic Task Manager.app`, which the Dock and ⌘-Tab show (T-537).
/// The main program stays `atm-app` (dev builds have no bundle, so their Dock shows that) and the CLI `atm`
#[test]
fn the_app_and_its_bundle_are_named_agentic_task_manager() {
    let conf: serde_json::Value =
        serde_json::from_str(include_str!("../tauri.conf.json")).expect("tauri.conf.json");
    assert_eq!(conf["productName"], menu::APP_NAME);
    assert_eq!(conf["mainBinaryName"], "atm-app");
    assert!(conf["bundle"]["macOS"]["bundleName"].is_null());
    assert!(!include_str!("../Info.plist").contains("<key>CFBundleName</key>"));
}

/// T-502: the policy Tauri serves the dashboard's page with lets it work as under `atm serve`: its inline styles
/// and `style` attributes apply (a nonce would make the browser ignore `'unsafe-inline'`), and `CompMD` loads and
/// fetches its files from atm's scheme and its frames' folder
#[test]
fn the_page_is_served_with_a_policy_it_works_under() {
    let app = tauri::test::mock_builder()
        .build(context())
        .expect("the mock app");
    let page = app
        .asset_resolver()
        .get("tasks-dashboard.html".into())
        .expect("the dashboard's page in the app's files");
    let csp = page.csp_header.unwrap_or_default();
    let shown: String = csp
        .split_whitespace()
        .filter(|w| !w.starts_with("'sha256-"))
        .collect::<Vec<_>>()
        .join(" ");
    let directive = |name: &str| {
        csp.split(';')
            .map(str::trim)
            .find(|d| d.starts_with(&format!("{name} ")))
            .unwrap_or_default()
            .to_owned()
    };
    assert!(!directive("style-src").contains("'nonce-"), "{shown}");
    let words = |name: &str| -> Vec<String> {
        directive(name)
            .split_whitespace()
            .map(str::to_owned)
            .collect()
    };
    let compmd: Value =
        serde_json::from_str(include_str!("../../../dashboard/dist/compmd-csp.json"))
            .expect("the dashboard's dist/compmd-csp.json");
    let runtime = &atm_runtime(compmd["version"].as_str().expect("the CompMD version"))[0];
    // The runtime by its exact path, never atm's whole folder; its WebAssembly fetched from the folder
    assert!(words("script-src").contains(runtime), "{shown}");
    assert!(
        !words("script-src")
            .iter()
            .any(|w| w == "atm://localhost/assets/compmd/"),
        "{shown}"
    );
    assert!(
        words("connect-src")
            .iter()
            .any(|w| w == "atm://localhost/assets/compmd/"),
        "{shown}"
    );
    for name in ["script-src", "connect-src"] {
        assert!(
            words(name)
                .iter()
                .any(|w| w == "compmd://localhost/frames/"),
            "{name}: {shown}"
        );
    }
}
