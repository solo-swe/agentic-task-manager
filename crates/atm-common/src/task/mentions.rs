use crate::ids::ProjectPath;

pub(super) fn mentioned_paths(text: &str) -> Vec<ProjectPath> {
    let mut paths = Vec::new();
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
            _ => {}
        }
    }
    paths
}

fn definition(line: &str) -> Option<&str> {
    let label_and_target = line.trim_start().strip_prefix('[')?;
    let (label, after) = label_and_target.split_once("]:")?;
    let target = after.split_whitespace().next();
    let written = target.map(|t| t.trim_start_matches('<').trim_end_matches('>'));
    written.filter(|_| !label.is_empty() && !label.contains(['[', ']']))
}

fn candidates(line: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = line;
    while let Some(at) = rest.find(['`', ']']) {
        let from = &rest[at..];
        let ticks = from.len() - from.trim_start_matches('`').len();
        if ticks > 0 {
            let (run, inside) = from.split_at(ticks);
            let end = inside.find(run);
            found.extend(end.map(|end| inside[..end].trim()));
            rest = end.map_or(inside, |end| &inside[end + ticks..]);
        } else if let Some(target) = from.strip_prefix("](") {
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

fn has_extension(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or_default();
    name.rsplit_once('.').is_some_and(|(_, extension)| {
        extension.starts_with(|c: char| c.is_ascii_alphabetic())
            && extension.chars().all(char::is_alphanumeric)
    })
}

#[cfg(test)]
mod tests;
