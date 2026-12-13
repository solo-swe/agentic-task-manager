//! The task folder's `README.md` (ATM-972): it tells whoever opens the folder, an agent above all, that its files are
//! atm's, and which of atm's skills to use instead. atm writes it from its built-in skills and never reads it back,
//! so it holds only atm's own text.

use std::path::Path;

use atm_common::skills::SKILLS;
use atm_common::{PathText, Result};
use serde::Serialize;

/// The file's name in the task folder.
pub const README_FILE: &str = "README.md";

/// Where a task folder's README stands against the text this atm writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadmeState {
    /// It holds this atm's text.
    Current,
    /// There is none.
    Missing,
    /// It holds other text: an older atm's, or an edit.
    Stale,
}

/// The README's text: the folder is atm's, the skills to use and what each is for, then `atm docs`.
#[must_use]
pub fn readme_text() -> String {
    let mut text = String::from(
        "# This folder is atm's\n\n\
         The files here (`tasks.json`, `inbox.json`, the code reviews, …) are kept by atm, the Agentic Task Manager. \
         **Never read or edit them directly**, by hand or with a script: atm reads and writes them, keeping the \
         project's rules, its locks and its history, and an edit made around it can lose someone else's change or \
         break the file.\n\n\
         ## Agents: use atm through its skills\n\n\
         `atm agents install` writes them where your harness reads skills.\n\n",
    );
    for skill in SKILLS {
        text.extend(["- `", skill.name, "`: ", &skill.summary(), "\n"]);
    }
    text.push_str(
        "\nFor everything else, run atm itself: `atm docs` lists its reference for agents (`atm docs commands`, \
         `atm docs rules`, …), and `atm --help` its commands.\n\n\
         atm writes this file (`atm db init`, `atm db migrate`) and rewrites it when its text is out of date.\n",
    );
    text
}

/// Where the README in `task_dir` stands.
#[must_use]
pub fn readme_state(task_dir: &Path) -> ReadmeState {
    match std::fs::read_to_string(task_dir.join(README_FILE)) {
        Ok(text) if text == readme_text() => ReadmeState::Current,
        Ok(_) => ReadmeState::Stale,
        Err(_) if task_dir.join(README_FILE).exists() => ReadmeState::Stale,
        Err(_) => ReadmeState::Missing,
    }
}

/// Write the README in `task_dir` unless it is current. Where it stood before.
///
/// # Errors
/// When it can't be written.
pub fn ensure_readme(task_dir: &Path) -> Result<ReadmeState> {
    let state = readme_state(task_dir);
    if state != ReadmeState::Current {
        let path = task_dir.join(README_FILE);
        std::fs::write(&path, readme_text())
            .map_err(|e| atm_common::Error::failed(format!("{}: {e}", path.shown())))?;
    }
    Ok(state)
}

/// `atm doctor`'s warning about the README in `task_dir`, when it is missing or out of date.
#[must_use]
pub fn readme_warning(task_dir: &Path) -> Option<String> {
    let said = match readme_state(task_dir) {
        ReadmeState::Current => return None,
        ReadmeState::Missing => "is missing",
        ReadmeState::Stale => "is out of date",
    };
    Some(format!(
        "{}/{README_FILE} {said}: it tells agents to use atm through its skills (atm db migrate writes it)",
        atm_common::TASK_DIR
    ))
}

#[cfg(test)]
mod tests;
