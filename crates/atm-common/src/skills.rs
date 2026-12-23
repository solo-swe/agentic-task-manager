//! The agent skills, built into atm (`build.rs` embeds `skills/`): what `atm agents install` writes is the version
//! that runs.

use std::sync::LazyLock;

use serde::{Serialize, Serializer};
use serde_json::Value;

include!(concat!(env!("OUT_DIR"), "/skills.rs"));

/// One of atm's skills: a folder of `skills/` at the repository's root, embedded in atm, which `atm agents install`
/// writes where the agent harnesses read skills. Said and served by its name.
#[derive(Debug, PartialEq, Eq)]
pub struct Skill {
    /// Its folder's name, and its frontmatter's `name` (`atm-…`).
    pub name: &'static str,
    /// Its `SKILL.md` as every harness reads it: the portable core, with LF line ends.
    pub text: &'static str,
}

static ALLOWED_TOOLS: LazyLock<Vec<(String, String)>> = LazyLock::new(|| {
    let data: Value =
        serde_json::from_str(CLAUDE_CODE_JSON).expect("skills/claude-code.json is valid JSON");
    data["allowed-tools"]
        .as_object()
        .expect("skills/claude-code.json has an allowed-tools object")
        .iter()
        .map(|(name, tools)| (name.clone(), tools.as_str().unwrap_or_default().to_string()))
        .collect()
});

impl Skill {
    /// The skill called `name`.
    #[must_use]
    pub fn named(name: &str) -> Option<&'static Self> {
        SKILLS.iter().find(|s| s.name == name)
    }

    /// What it is for: its frontmatter's `description` on one line, up to the "Use when …" that tells a harness when
    /// to start it. Empty when the description can't be found.
    #[must_use]
    pub fn summary(&self) -> String {
        let Some(head) = self
            .text
            .strip_prefix("---\n")
            .and_then(|t| t.split_once("\n---\n"))
        else {
            return String::new();
        };
        let mut lines = head
            .0
            .lines()
            .skip_while(|l| !l.starts_with("description:"));
        let Some(first) = lines.next() else {
            return String::new();
        };
        let first = first.trim_start_matches("description:").trim();
        let mut words: Vec<&str> = if first == ">" || first == "|" {
            Vec::new()
        } else {
            vec![first]
        };
        words.extend(lines.take_while(|l| l.starts_with(' ')).map(str::trim));
        let text = words.join(" ");
        text.split_once(" Use when")
            .map_or(text.as_str(), |(what, _)| what)
            .trim()
            .to_owned()
    }

    /// Claude Code's pre-approved commands for it (its `allowed-tools`, from `skills/claude-code.json`); none when
    /// it has none, or an empty list.
    #[must_use]
    pub fn claude_code_allowed_tools(&self) -> Option<&'static str> {
        ALLOWED_TOOLS
            .iter()
            .find(|(name, _)| name == self.name)
            .map(|(_, tools)| tools.as_str())
            .filter(|tools| !tools.is_empty())
    }

    /// Its `SKILL.md` for a harness that reads `allowed-tools`: Claude Code's pre-approved commands added at the end of
    /// its frontmatter. As it is when it has none, or no frontmatter closed by a `---` line.
    #[must_use]
    pub fn text_with_allowed_tools(&self) -> String {
        match (
            self.claude_code_allowed_tools(),
            self.text.split_once("\n---\n"),
        ) {
            (Some(tools), Some((head, body))) => {
                format!("{head}\nallowed-tools: {tools}\n---\n{body}")
            }
            _ => self.text.to_string(),
        }
    }
}

impl Serialize for Skill {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name)
    }
}

// Served by its name, as its `Serialize` has it
impl specta::Type for Skill {
    fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
        <String as specta::Type>::definition(types)
    }
}

#[cfg(test)]
mod tests;
