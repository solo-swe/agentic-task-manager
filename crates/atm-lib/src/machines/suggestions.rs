//! What the Add machine dialog suggests under its host field (docs/remote-projects-design.md §3.2, ATM-1037): the
//! `Host` aliases of the user's `~/.ssh/config`, each a name `ssh` reaches. Only those lines are read: nothing else of
//! the file (a key's path, a user, a proxy) is kept or shown. A file that is missing or can't be read suggests
//! nothing, without a word: suggestions are a convenience, not a step.

use serde::Serialize;

/// The most of `~/.ssh/config` read: a larger file's first part only.
pub const MAX_SSH_CONFIG: u64 = 256 * 1024;

/// The most suggestions given.
pub const MAX_SUGGESTIONS: usize = 64;

/// A host the dialog suggests, and where it was found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct MachineSuggestion {
    pub host: String,
    pub source: SuggestionSource,
}

/// Where a suggestion was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum SuggestionSource {
    /// A `Host` alias of `~/.ssh/config`
    SshConfig,
}

/// The aliases `text`'s `Host` lines name, in order, each once: a pattern (with `*`, `?` or `!`) is no host `ssh`
/// reaches by that name, so it is left out, as is an alias that couldn't be a host (one starting with `-`). The keyword
/// is matched in any case, followed by spaces or `=`, and an alias may be quoted.
#[must_use]
pub fn ssh_config_hosts(text: &str) -> Vec<String> {
    let mut hosts: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let Some((keyword, rest)) = line.split_once(|c: char| c.is_whitespace() || c == '=') else {
            continue;
        };
        if !keyword.eq_ignore_ascii_case("host") {
            continue;
        }
        let aliases = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '=');
        for alias in aliases.split_whitespace().map(|a| a.trim_matches('"')) {
            let pattern = alias.contains(['*', '?', '!']);
            if !alias.is_empty()
                && !pattern
                && !alias.starts_with('-')
                && !hosts.iter().any(|h| h == alias)
            {
                hosts.push(alias.to_string());
            }
        }
    }
    hosts.truncate(MAX_SUGGESTIONS);
    hosts
}

#[cfg(test)]
mod tests;
