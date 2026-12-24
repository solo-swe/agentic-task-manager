use super::{Error, Project, Result, TASK_DIR, vcs};
use atm_vcs::Vcs;

mod watch;

/// Be told when the project's working copy changes in a way a live review shows (ATM-607), until the subscription is
/// dropped: a settled burst of changes in its folder that touches a file git doesn't ignore, outside `.git/` and atm's
/// task folder (never part of a review). `on_change` runs on the watcher's thread.
///
/// # Errors
/// The project isn't in git (reviews are of changes in git), or its folder can't be watched.
pub fn subscribe_working_copy(
    project: &Project,
    on_change: atm_db::subscription::OnChange,
) -> Result<atm_db::subscription::Subscription> {
    let vcs = vcs(project)?;
    project
        .root()
        .ok_or_else(|| Error::failed("this project has no folder to watch"))
        .and_then(|root| watch::working_copy(vcs, root, on_change))
}

pub(super) fn shows_change(
    vcs: &Vcs,
    root: &std::path::Path,
    paths: &[std::path::PathBuf],
) -> bool {
    vcs.any_not_ignored(&reviewable(root, paths))
}

pub(super) fn reviewable(
    root: &std::path::Path,
    paths: &[std::path::PathBuf],
) -> Vec<atm_common::ProjectPath> {
    paths
        .iter()
        .filter_map(|path| {
            let rel = path.strip_prefix(root).ok()?;
            let first = rel.components().next()?.as_os_str();
            if first == ".git" || first == TASK_DIR {
                return None;
            }
            atm_common::ProjectPath::parse(&rel.to_string_lossy().replace('\\', "/")).ok()
        })
        .collect()
}

#[cfg(test)]
mod tests;
