//! The app's commands are listed in its manifest, so a window may call one only when its capability allows it
//! (`capabilities/`, least privilege: docs/guides/tauri.md). Without that list Tauri lets any page call every command,
//! a page on `CompMD`'s frames' scheme too (`CompMD`'s Tauri chapter).
//!
//! On Windows the app needs Common Controls v6 (`windows-app-manifest.xml`). Tauri's build embeds that manifest in
//! the app's binary only, so the tests' executable would start without it and stop at once
//! (`STATUS_ENTRYPOINT_NOT_FOUND`); the linker embeds it in every executable of the crate instead.

#![allow(
    clippy::disallowed_types,
    reason = "the build writes Tauri's configuration, JSON, for the build alone"
)]

fn main() {
    let compmd = compmd_version();
    // CompMD's bundle (the sandbox's frames and the packs' modules), which the dashboard's build wrote beside its
    // compmd.js (`dashboard/vite.compmd.config.ts`), embedded for CompMD's plugin to serve (ADR-006): before Tauri's
    // own step, as CompMD's guide has it. Without one it warns, and the app shows no diagram
    tauri_plugin_compmd::build::bundle(format!(
        "../../dashboard/dist/assets/compmd/{compmd}/compmd"
    ));
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    let policies = with_compmd_policy(&compmd);
    let mut attributes = tauri_build::Attributes::new().app_manifest(manifest);
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    if msvc {
        attributes = attributes
            .windows_attributes(tauri_build::WindowsAttributes::new_without_app_manifest());
        let xml = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("windows-app-manifest.xml");
        println!("cargo:rerun-if-changed={}", xml.display());
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", xml.display());
    }
    tauri_build::try_build(attributes).expect("the app's Tauri build");
    embed_assets(&compmd);
    fill_tauri_asset_cache(&policies);
}

/// The app's commands, each a window's capability may allow (`allow-<name>`): the list `lib.rs`'s `app_commands!`
/// gives Tauri, in the same order.
const COMMANDS: &[&str] = &[
    "version",
    "list_workspaces",
    "list_projects",
    "workspace_members",
    "search",
    "project_tasks",
    "project_stats",
    "project_sync",
    "project_tally",
    "project_task",
    "task_changes",
    "project_graph",
    "project_sprints",
    "project_releases",
    "project_work",
    "project_clashes",
    "project_history",
    "claims",
    "worktrees",
    "document",
    "file",
    "logo",
    "project_reviews",
    "project_review",
    "project_annotations",
    "subscribe_workspace",
    "subscribe_project",
    "subscribe_working_copy",
    "unsubscribe",
    "agents_status",
    "connect_agents",
    "create_review",
    "close_review",
    "set_review_tasks",
    "set_review_baseline",
    "submit_review_decision",
    "add_review_comment",
    "update_review_comment",
    "reply_to_review_comment",
    "poke_review",
    "reopen_review",
    "list_review_drafts",
    "add_review_draft",
    "update_review_draft",
    "remove_review_draft",
    "project_documents",
    "inbox_asked",
    "add_task",
    "edit_task",
    "undo_task",
    "redo_task",
    "settle_clash",
    "move_task_status",
    "comment_on_task",
    "resolve_task_thread",
    "project_timeline",
    "timeline",
    "customization",
    "customize",
    "remote_request",
    "subscribe_machine",
    "retry_machine",
    "subscribe_remote",
    "list_machines",
    "machine_suggestions",
    "add_machine",
    "rename_machine",
    "remove_machine",
    "machine_projects",
    "add_remote_projects",
    "create_workspace",
    "edit_workspace",
    "delete_workspace",
    "add_workspace_project",
    "set_up_workspace_project",
    "move_workspace_project",
    "move_remote_project",
    "remove_remote_project",
    "remove_workspace_project",
    "prune_workspace",
    "choose_folder",
    "subscribe_links",
    "check_update",
    "install_update",
    "restart_app",
    "shell",
    "set_title",
    "open_window",
    "subscribe_menu",
    "menu",
    "menu_state",
    "minimize",
    "print_window",
    "toggle_maximize",
    "close_window",
    "start_dragging",
    "save_tabs",
    "restored_tabs",
    "pinned_tabs",
    "set_pinned_tabs",
    "subscribe_pinned_tabs",
    "reload_window",
    "needs_you",
    "open_url",
    "quick_add_shortcut",
    "set_quick_add_shortcut",
];

/// Tauri's asset cache, filled before the crate compiles (ATM-559). `generate_context!` compresses each of the
/// dashboard's files into `OUT_DIR/tauri-codegen-assets/<hash>.<ext>`, writing a file in place when it isn't there yet.
/// `cargo test` and `cargo clippy --all-targets` compile the library twice at once (the library itself and its tests),
/// so one expansion could find the page there half-written by the other and embed it so: it wouldn't decompress, and
/// the app would have no page. Running Tauri's own code generation here first, once, with what the macro uses (the
/// config, and `dev` as Tauri's `custom-protocol` feature has it), writes every file whole before either compile; the
/// macro then finds them all, with the window's `policies` as the macro has them ([`with_compmd_policy`]). Its generated
/// code is thrown away.
fn fill_tauri_asset_cache(policies: &serde_json::Value) {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    // The dashboard's build, which the app embeds (the config's frontendDist)
    println!(
        "cargo:rerun-if-changed={}",
        manifest.join("../../dashboard/dist").display()
    );
    let (mut config, config_parent) = tauri_codegen::get_config(&manifest.join("tauri.conf.json"))
        .expect("the app's tauri.conf.json");
    config.app.security.csp =
        Some(serde_json::from_value(policies["csp"].clone()).expect("the window's csp"));
    config.app.security.dev_csp =
        Some(serde_json::from_value(policies["devCsp"].clone()).expect("the window's devCsp"));
    // reason: the root path only names the crate in the code thrown away; its type is proc-macro2's, which would be
    // one more build-dependency just to spell `TokenStream::default()`
    #[allow(clippy::default_trait_access)]
    tauri_codegen::context_codegen(tauri_codegen::ContextData {
        dev: tauri_build::is_dev(),
        config,
        config_parent,
        root: Default::default(),
        capabilities: None,
        assets: None,
        test: false,
    })
    .expect("Tauri's code generation, as generate_context! runs it");
}

/// `CompMD`'s part of the window's policy (ATM-1029): atm's runtime of `version` by its exact path, then the sources
/// `CompMD`'s `cspFor` names for the app's `CompMD` origins, which the dashboard's build wrote beside the page
/// (`dashboard/build/compmd-csp.ts`), added to atm's own part, `tauri.conf.json`'s `csp` and `devCsp`, each source a
/// directive lacks after its own. Given as `TAURI_CONFIG`,
/// which `generate_context!` merges over the file as the crate compiles (Tauri's own build step reads no policy): a
/// `TAURI_CONFIG` already set (`tauri build --config`) is kept, and its own policy, if it has one, is the one added
/// to. Returns the two policies, `csp` and `devCsp`, for the asset cache's code generation.
///
/// # Panics
/// When the dashboard's build wrote no policy, or `tauri.conf.json` or `TAURI_CONFIG` isn't JSON.
fn with_compmd_policy(version: &str) -> serde_json::Value {
    use serde_json::{Map, Value};
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let file = manifest.join("../../dashboard/dist/compmd-csp.json");
    println!("cargo:rerun-if-changed={}", file.display());
    let text = std::fs::read_to_string(&file).unwrap_or_else(|error| {
        panic!(
            "{}: {error}: run `cargo make dashboard` first",
            file.display()
        )
    });
    let compmd: Value =
        serde_json::from_str(&text).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
    let conf = manifest.join("tauri.conf.json");
    let mut effective: Value = serde_json::from_str(
        &std::fs::read_to_string(&conf).unwrap_or_else(|e| panic!("{}: {e}", conf.display())),
    )
    .unwrap_or_else(|error| panic!("{}: {error}", conf.display()));
    let mut patch: Value = std::env::var("TAURI_CONFIG").map_or_else(
        |_| Value::Object(Map::new()),
        |given| serde_json::from_str(&given).expect("TAURI_CONFIG is JSON"),
    );
    merge_patch(&mut effective, &patch);
    // atm's own runtime by its exact path, in both forms of its scheme: `atm:` serves the version embedded, nothing else
    // there runs as a script
    let runtime: Vec<Value> = ["atm://localhost", "http://atm.localhost"]
        .iter()
        .map(|origin| Value::String(format!("{origin}/assets/compmd/{version}/compmd.js")))
        .collect();
    let asked: Vec<(String, Value)> =
        std::iter::once(("script-src".to_owned(), Value::Array(runtime)))
            .chain(compmd["app"].as_object().cloned().unwrap_or_default())
            .collect();
    for key in ["csp", "devCsp"] {
        let mut policy = effective["app"]["security"][key]
            .as_object()
            .cloned()
            .unwrap_or_default();
        for (directive, sources) in &asked {
            let mut list: Vec<String> = policy
                .get(directive)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .split_whitespace()
                .map(str::to_owned)
                .collect();
            for source in sources
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                if !list.iter().any(|own| own == source) {
                    list.push(source.to_owned());
                }
            }
            policy.insert(directive.clone(), Value::String(list.join(" ")));
        }
        patch["app"]["security"][key] = Value::Object(policy);
    }
    println!("cargo:rustc-env=TAURI_CONFIG={patch}");
    patch["app"]["security"].take()
}

/// `patch` merged over `target` as JSON Merge Patch (RFC 7396) has it, as Tauri merges `TAURI_CONFIG`.
fn merge_patch(target: &mut serde_json::Value, patch: &serde_json::Value) {
    let Some(fields) = patch.as_object() else {
        *target = patch.clone();
        return;
    };
    if !target.is_object() {
        *target = serde_json::Value::Object(serde_json::Map::new());
    }
    let object = target.as_object_mut().expect("made an object above");
    for (key, value) in fields {
        if value.is_null() {
            object.remove(key);
        } else {
            merge_patch(
                object.entry(key.clone()).or_insert(serde_json::Value::Null),
                value,
            );
        }
    }
}

/// Where the dashboard's `CompMD` build is: `dashboard/dist/assets/compmd/<version>/`.
fn compmd_root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dashboard/dist/assets/compmd")
}

/// The `CompMD` version the page asks for (ATM-966): the installed processor's, read from the same `package.json` as
/// the dashboard's build reads it (`dashboard/build/compmd.ts`), so the app embeds the runtime the page loads. Taking
/// whichever runtime `dist/` held let a page built alone (`build:page`, `watch:page`) after a `CompMD` update ask for
/// a version the app didn't have: the scheme refused it, and the page said Markdown couldn't be formatted.
///
/// # Panics
/// When the dashboard's packages aren't installed, or the processor's `package.json` has no version.
fn compmd_version() -> String {
    let package = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../dashboard/node_modules/@compmd/processor/package.json");
    println!("cargo:rerun-if-changed={}", package.display());
    let text = std::fs::read_to_string(&package).unwrap_or_else(|error| {
        panic!(
            "{}: {error}: run `cargo make dashboard` first (it installs the dashboard's packages)",
            package.display()
        )
    });
    let json: serde_json::Value = serde_json::from_str(&text)
        .unwrap_or_else(|error| panic!("{}: {error}", package.display()));
    json["version"]
        .as_str()
        .unwrap_or_else(|| panic!("{} has no version", package.display()))
        .to_owned()
}

/// What the app serves on its `atm:` scheme (`src/assets.rs`, ADR-006): `CompMD`'s processor and sandbox for the
/// page, `compmd.js` and its `WebAssembly` (the processor's, and `@compmd/host`'s, which resolving registry packs
/// loads, ATM-897), `version`'s, at the paths `atm serve` gives them. Not the sandbox's frames or the
/// packs' modules: `CompMD`'s plugin serves those, from the bundle `bundle()` embeds. Written to
/// `OUT_DIR/atm_assets.rs` as `ATM_ASSETS`.
///
/// # Panics
/// When the dashboard's build has no `CompMD` runtime of `version`: the app would show no Markdown formatted, so the
/// build says so, and which version it has instead.
fn embed_assets(version: &str) {
    use std::fmt::Write as _;
    let root = compmd_root();
    println!("cargo:rerun-if-changed={}", root.display());
    let dir = root.join(version);
    let mut found = Vec::new();
    // In name order, as the folder listed them before (the app's integration test names them so)
    for file in [
        "compmd.js",
        "compmd_host_wasm_bg.wasm",
        "compmd_wasm_bg.wasm",
    ] {
        if dir.join(file).is_file() {
            println!("cargo:rerun-if-changed={}", dir.join(file).display());
            found.push((format!("assets/compmd/{version}/{file}"), dir.join(file)));
        }
    }
    if !found.iter().any(|(path, _)| path.ends_with("/compmd.js")) {
        let built: Vec<String> = std::fs::read_dir(&root)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.path().is_dir())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        let instead = if built.is_empty() {
            "none".to_string()
        } else {
            built.join(", ")
        };
        panic!(
            "{} has no CompMD {version} (compmd.js), the version the page asks for (it has {instead}): run `cargo \
             make dashboard` first",
            root.display()
        );
    }
    let mut code = String::from(
        "/// The files the app serves on its `atm:` scheme, embedded by `build.rs`: (path, bytes).\n\
         pub static ATM_ASSETS: &[(&str, &[u8])] = &[\n",
    );
    for (served, path) in &found {
        let absolute = std::fs::canonicalize(path).expect("a file just listed");
        let _ = writeln!(
            code,
            "    ({served:?}, include_bytes!({:?})),",
            absolute.display().to_string()
        );
    }
    code.push_str("];\n");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    std::fs::write(out.join("atm_assets.rs"), code).expect("the build folder is writable");
}
