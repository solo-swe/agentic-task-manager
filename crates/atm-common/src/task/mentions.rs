//! The paths of the project a task's text mentions, as task text links files (`atm docs tasks`): in inline code
//! (`` `docs/x.md` ``) or as a Markdown link's target, inline (`[routes](docs/x.md#routes)`) or in a reference's
//! definition (`[routes]: docs/x.md#routes`). Fenced code blocks are left
//! out: they hold commands, output and diagrams, not references to the task's files.

use crate::ids::ProjectPath;

/// The paths `text` mentions, in the order they appear, each as often as it does.
pub(super) fn mentioned_paths(text: &str) -> Vec<ProjectPath> {
    let mut paths = Vec::new();
    // The marker of the fenced block the line is in
    let mut fence: Option<&str> = None;
    for line in text.lines() {
        let trimmed = line.trim_start();
        let marker = ["```", "~~~"].into_iter().find(|m| trimmed.starts_with(m));
        match (fence, marker) {
            (None, Some(opening)) => fence = Some(opening),
            (Some(open), Some(closing)) if open == closing => fence = None,
            (None, None) => {
                let found =
                    definition(line).map_or_else(|| candidates(line), |target| vec![target]);
                paths.extend(found.into_iter().filter_map(as_project_path));
            }
            // A line inside a block, or another marker there
            _ => {}
        }
    }
    paths
}

/// The target a reference link's definition gives (`[routes]: docs/x.md#routes "Title"`), its title left off; none
/// for any other line.
fn definition(line: &str) -> Option<&str> {
    let label_and_target = line.trim_start().strip_prefix('[')?;
    let (label, after) = label_and_target.split_once("]:")?;
    let target = after.split_whitespace().next();
    let written = target.map(|t| t.trim_start_matches('<').trim_end_matches('>'));
    written.filter(|_| !label.is_empty() && !label.contains(['[', ']']))
}

/// What one line's inline code spans hold, and its links' targets, in order: a link written inside code is code.
fn candidates(line: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = line;
    while let Some(at) = rest.find(['`', ']']) {
        let from = &rest[at..];
        let ticks = from.len() - from.trim_start_matches('`').len();
        if ticks > 0 {
            // A span closes at the next run of as many backticks; without one, they are text
            let (run, inside) = from.split_at(ticks);
            let end = inside.find(run);
            found.extend(end.map(|end| inside[..end].trim()));
            rest = end.map_or(inside, |end| &inside[end + ticks..]);
        } else if let Some(target) = from.strip_prefix("](") {
            // The target ends at its closing parenthesis; a title after it is not part of it
            let end = target.find(')').unwrap_or(target.len());
            let written = target[..end].split_whitespace().next().unwrap_or_default();
            found.push(written.trim_start_matches('<').trim_end_matches('>'));
            rest = &target[end..];
        } else {
            rest = &from[1..];
        }
    }
    found
}

/// `candidate` as a path in the project, when it reads as one: from the root, a folder's path or a file with an
/// extension, its place in the file (`#routes`, `:40`) left off. Not a command, a URL, a version, a name in code or a
/// path outside the project.
fn as_project_path(candidate: &str) -> Option<ProjectPath> {
    let path = candidate.split([':', '#', '?']).next().unwrap_or_default();
    let path = path.strip_prefix("./").unwrap_or(path);
    let allowed = |c: char| c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | '/');
    let shaped = path.chars().all(allowed)
        && !path.starts_with('-')
        && !path.contains("//")
        && (path.contains('/') && path.chars().any(char::is_alphabetic) || has_extension(path));
    shaped.then(|| ProjectPath::parse(path).ok()).flatten()
}

/// Whether the last part of `path` is a file name with an extension (`a.rs`, `.gitignore`): one that starts with a
/// letter, so a version (`0.41.0`) is not one.
fn has_extension(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or_default();
    name.rsplit_once('.').is_some_and(|(_, extension)| {
        extension.starts_with(|c: char| c.is_ascii_alphabetic())
            && extension.chars().all(char::is_alphanumeric)
    })
}

#[cfg(test)]
mod tests;
