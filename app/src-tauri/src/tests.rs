use super::*;
use serde_json::{Value, json};

mod ipc;
mod lifecycle;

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

const ATM_COMPMD: &str = "atm://localhost/assets/compmd/ http://atm.localhost/assets/compmd/";

fn atm_runtime(version: &str) -> Vec<String> {
    ["atm://localhost", "http://atm.localhost"]
        .iter()
        .map(|origin| format!("{origin}/assets/compmd/{version}/compmd.js"))
        .collect()
}
const COMPMD_ORIGINS: [&str; 2] = ["compmd://localhost/", "http://compmd.localhost/"];

fn directives(policy: &str) -> std::collections::BTreeMap<String, Vec<String>> {
    policy
        .split(';')
        .filter_map(|part| {
            let mut words = part.split_whitespace().map(str::to_owned);
            Some((words.next()?, words.collect()))
        })
        .collect()
}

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

#[test]
fn the_windows_csp_is_strict() {
    let conf: Value =
        serde_json::from_str(include_str!("../tauri.conf.json")).expect("tauri.conf.json");
    let csp = &conf["app"]["security"]["csp"];
    assert_eq!(csp["default-src"], json!("'none'"));
    assert_eq!(csp["script-src"], json!("'wasm-unsafe-eval'"));
    assert_eq!(csp["img-src"], json!("'self' data: blob: https: http:"));
    assert_eq!(csp["font-src"], json!("data:"));
    assert_eq!(
        csp["connect-src"],
        json!(format!(
            "ipc: http://ipc.localhost {ATM_COMPMD} {} https: http:",
            compmd_registries()
        ))
    );
    assert!(csp.get("frame-src").is_none());
    assert_eq!(csp["frame-ancestors"], json!("'none'"));
    assert_eq!(csp["form-action"], json!("'none'"));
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
    assert_eq!(conf["app"]["security"]["freezePrototype"], json!(false));
    assert!(
        crate::freeze::SCRIPT
            .contains("if (window.top === window) Object.freeze(Object.prototype);")
    );
    assert_eq!(conf["app"]["withGlobalTauri"], json!(false));
    assert_eq!(
        conf["app"]["security"]["dangerousDisableAssetCspModification"],
        json!(["style-src"])
    );
    let dev = built_policy(true);
    for (directive, sources) in &built {
        let mut expected = sources.clone();
        if directive == "connect-src" {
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

#[test]
fn the_app_starts_with_its_plugins() {
    with_plugins(tauri::test::mock_builder())
        .build(context())
        .expect("the app with its plugins");
}

#[test]
fn the_apps_identifier_is_atms() {
    let conf: serde_json::Value =
        serde_json::from_str(include_str!("../tauri.conf.json")).expect("tauri.conf.json");
    assert_eq!(conf["identifier"], atm_common::home::APP_ID);
}

#[test]
fn the_app_and_its_bundle_are_named_agentic_task_manager() {
    let conf: serde_json::Value =
        serde_json::from_str(include_str!("../tauri.conf.json")).expect("tauri.conf.json");
    assert_eq!(conf["productName"], menu::APP_NAME);
    assert_eq!(conf["mainBinaryName"], "atm-app");
    assert!(conf["bundle"]["macOS"]["bundleName"].is_null());
    assert!(!include_str!("../Info.plist").contains("<key>CFBundleName</key>"));
}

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
