//! Embed the agent skills (`skills/atm-*/SKILL.md`, and Claude Code's pre-approvals in `skills/claude-code.json`) in
//! the binary, so `atm agents install` writes the skills of the version that runs (T-442, docs/porting-to-rust.md §2).
//! The dashboard isn't read here: atm-common is built before it (ATM-1195), and atm-api embeds it.

use std::fmt::Write as _;
use std::path::Path;
use std::{env, fs};

/// A file's text with LF line ends, whatever the checkout made them (git on Windows writes CRLF): the skills atm
/// installs are the same on every platform.
fn text_of(file: &Path) -> String {
    fs::read_to_string(file)
        .unwrap_or_else(|e| panic!("{}: {e}", file.display()))
        .replace("\r\n", "\n")
}

fn main() {
    let manifest = env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let skills = Path::new(&manifest)
        .join("../../skills")
        .canonicalize()
        .expect("skills/ is at the repository's root");
    println!("cargo:rerun-if-changed={}", skills.display());
    let mut names: Vec<String> = fs::read_dir(&skills)
        .expect("skills/ can be read")
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let mut code = String::from("/// The skills, by name.\npub static SKILLS: &[Skill] = &[\n");
    for name in &names {
        let file = skills.join(name).join("SKILL.md");
        println!("cargo:rerun-if-changed={}", file.display());
        writeln!(
            code,
            "    Skill {{ name: {name:?}, text: {:?} }},",
            text_of(&file)
        )
        .expect("writing to a String");
    }
    code.push_str("];\n\n/// `skills/claude-code.json`: Claude Code's pre-approved commands for each skill.\n");
    let tools = skills.join("claude-code.json");
    println!("cargo:rerun-if-changed={}", tools.display());
    writeln!(
        code,
        "pub static CLAUDE_CODE_JSON: &str = {:?};",
        text_of(&tools)
    )
    .expect("writing to a String");
    let out = Path::new(&env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("skills.rs");
    fs::write(out, code).expect("OUT_DIR is writable");
}
