use std::fmt::Write as _;
use std::path::{Path, PathBuf};

const EXTENSIONS: [&str; 3] = ["js", "wasm", "html"];

fn plain(segment: &str) -> bool {
    let mut chars = segment.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '@')
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '@' | '-'))
}

fn walk(dir: &Path, relative: &str, found: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_symlink() || !plain(&name) {
            continue;
        }
        let path = entry.path();
        let served = if relative.is_empty() {
            name.clone()
        } else {
            format!("{relative}/{name}")
        };
        if kind.is_dir() {
            walk(&path, &served, found);
        } else if kind.is_file()
            && path
                .extension()
                .is_some_and(|e| EXTENSIONS.iter().any(|x| e == *x))
        {
            found.push((served, path));
        }
    }
}

fn walk_all(dir: &Path, relative: &str, found: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_symlink() || !plain(&name) {
            continue;
        }
        let served = if relative.is_empty() {
            name.clone()
        } else {
            format!("{relative}/{name}")
        };
        if kind.is_dir() {
            walk_all(&entry.path(), &served, found);
        } else if kind.is_file() {
            found.push((served, entry.path()));
        }
    }
}

fn table(code: &mut String, doc: &str, name: &str, files: &[(String, PathBuf)]) {
    let _ = writeln!(code, "/// {doc}\npub static {name}: &[(&str, &[u8])] = &[");
    for (served, path) in files {
        let absolute = std::fs::canonicalize(path).expect("a file just listed");
        let _ = writeln!(
            code,
            "    ({served:?}, include_bytes!({:?})),",
            absolute.display().to_string()
        );
    }
    code.push_str("];\n");
}

fn check_page(manifest: &Path) {
    let page = manifest.join("../../dashboard/dist/tasks-dashboard.html");
    println!("cargo:rerun-if-changed={}", page.display());
    assert!(
        page.is_file(),
        "dashboard/dist/tasks-dashboard.html is missing: atm embeds the dashboard, so build it first \
         (`cargo make dashboard`)"
    );
    let policy = manifest.join("../../dashboard/dist/compmd-csp.json");
    println!("cargo:rerun-if-changed={}", policy.display());
    assert!(
        policy.is_file(),
        "dashboard/dist/compmd-csp.json is missing: atm embeds CompMD's part of the page's policy, so build the \
         dashboard first (`cargo make dashboard`)"
    );
}

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    check_page(&manifest);
    let assets = manifest.join("../../dashboard/dist/assets");
    println!("cargo:rerun-if-changed={}", assets.display());
    let mut found = Vec::new();
    walk(&assets, "", &mut found);
    found.retain(|(served, _)| served.split('/').nth(2).is_none_or(|s| s != "compmd"));
    assert!(
        !found.is_empty(),
        "dashboard/dist/assets/ is missing: atm embeds CompMD's runtime, so build the dashboard first \
         (`cargo make dashboard`)"
    );
    let versions: Vec<String> = std::fs::read_dir(assets.join("compmd"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        versions.len() == 1,
        "dashboard/dist/assets/compmd/ must hold one CompMD version folder, not {versions:?}: build the dashboard \
         again (`cargo make dashboard` clears that folder first)"
    );
    let version = versions[0].clone();
    let mut bundle = Vec::new();
    walk_all(
        &assets.join("compmd").join(&version).join("compmd"),
        "",
        &mut bundle,
    );
    assert!(
        bundle.iter().any(|(path, _)| path == "manifest.json"),
        "dashboard/dist/assets/compmd/{version}/compmd/ has no CompMD bundle (manifest.json): build the dashboard \
         again (`cargo make dashboard`)"
    );
    let mut code = String::new();
    table(
        &mut code,
        "The embedded assets: (path under `/assets/`, bytes).",
        "ASSETS",
        &found,
    );
    let _ = writeln!(
        code,
        "/// The `CompMD` version whose bundle is embedded: served under `/assets/compmd/<version>/compmd/`.\n\
         pub const COMPMD_VERSION: &str = {version:?};"
    );
    table(
        &mut code,
        "`CompMD`'s bundle (ADR-006): (path from its root, bytes), for `compmd_host::Bundle::embedded`.",
        "COMPMD_BUNDLE",
        &bundle,
    );
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets it")).join("assets.rs");
    std::fs::write(out, code).expect("the build folder is writable");
}
