//! Setting the task folder up in git: the merge driver registered in the clone's config, and `.gitattributes` naming the task
//! files it merges.

use std::path::Path;

use atm_common::PathText;

use atm_common::{Error, Result};

use super::paths::Paths;

/// What `.gitattributes` gets: `atm` itself is defined in each clone's git config, which can't be committed.
const GITATTRIBUTES_LINES: &str = "# 'atm' is defined in each clone's git config (merge.atm.driver), registered by the atm plugin on every run.\n\
     # Without it, git merges tasks.json line by line as usual.\n\
     tasks.json merge=atm\n";
/// The archive's line, added when a project first archives.
const ARCHIVE_ATTRIBUTES_LINE: &str = "tasks-archive.json merge=atm";
/// The code reviews' two text files (docs/code-review-design.md §4), merged by atm too.
const REVIEW_ATTRIBUTES_LINES: [&str; 2] = [
    "reviews/*/review.md merge=atm",
    "reviews/*/comments.md merge=atm",
];
/// The inbox and its archive (docs/inbox-design.md §8, ATM-759), merged item by item.
const INBOX_ATTRIBUTES_LINES: [&str; 2] = ["inbox.json merge=atm", "inbox-archive.json merge=atm"];

/// Whether the project at `paths` is in a git repository: the one way atm asks.
#[must_use]
pub fn in_git(paths: &Paths) -> bool {
    paths
        .git
        .ask(&["rev-parse", "--git-dir"], &paths.root)
        .is_some()
}

/// `path` relative to `root`, as git is given it (the path itself when it isn't under `root`), with `/` between its
/// parts on every platform: git takes them on Windows too, and atm's output is the same everywhere.
#[must_use]
pub fn rel(root: &Path, path: &Path) -> String {
    match path.strip_prefix(root) {
        Ok(relative) => relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/"),
        Err(_) => path.shown(),
    }
}

/// Whether git tracks `path` in the project's repository.
#[must_use]
pub fn is_tracked(paths: &Paths, path: &Path) -> bool {
    let root = &paths.root;
    paths
        .git
        .ask(
            &["ls-files", "--error-unmatch", "--", &rel(root, path)],
            root,
        )
        .is_some()
}

/// Stage `files` in the project's repository (when it is one).
pub fn stage(paths: &Paths, files: &[&Path]) {
    let root = &paths.root;
    let relative: Vec<String> = files.iter().map(|p| rel(root, p)).collect();
    let mut args = vec!["add", "--"];
    args.extend(relative.iter().map(String::as_str));
    // Staging is a courtesy: the change is in the file either way
    let _ = paths.git.ask(&args, root);
}

/// The command git runs to merge the task files: this atm, quoted for the shell, given the three versions and the
/// path being merged (`%P`, which tells a review's files from the task files).
#[must_use]
pub fn launcher_command() -> String {
    let exe = std::env::current_exe().map_or_else(|_| "atm".into(), |p| p.shown());
    format!(
        "'{}' db merge-driver %O %A %B %P",
        exe.replace('\'', "'\\''")
    )
}

fn write(path: &Path, text: &str) -> Result<()> {
    std::fs::write(path, text).map_err(|e| Error::failed(format!("{}: {e}", path.shown())))
}

/// The merge driver's work in git, decided before any of it is done, so `atm db init --dry-run` announces exactly
/// what the real run then does (ATM-971).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MergeDriverSetup {
    /// Whether the project is in a git repository; without one there is nothing to set up.
    pub git: bool,
    /// The driver's entries in the clone's config are missing, or point at another atm.
    pub register: bool,
    /// The task folder's `.gitattributes` doesn't name `tasks.json` as merged by atm yet.
    pub add_gitattributes: bool,
}

/// The driver's entries in the clone's git config, pointing at this atm.
fn driver_config() -> [(&'static str, String); 2] {
    [
        (
            "merge.atm.name",
            "atm: merge tasks.json task by task".to_owned(),
        ),
        ("merge.atm.driver", launcher_command()),
    ]
}

/// What [`set_up_merge_driver`] would do now, changing nothing.
#[must_use]
pub fn merge_driver_setup(paths: &Paths) -> MergeDriverSetup {
    if !in_git(paths) {
        return MergeDriverSetup::default();
    }
    let (git, root) = (&paths.git, &paths.root);
    let register = driver_config()
        .iter()
        .any(|(key, value)| git.ask(&["config", "--get", key], root).as_deref() != Some(value));
    let text = std::fs::read_to_string(paths.dir.join(".gitattributes")).unwrap_or_default();
    MergeDriverSetup {
        git: true,
        register,
        add_gitattributes: !text.lines().any(|l| l == "tasks.json merge=atm"),
    }
}

/// In git: `tasks.json merge=atm` in the task folder's `.gitattributes` (staged when added), and the driver registered
/// in the clone's config, pointing at this atm. Returns whether `.gitattributes` changed.
///
/// # Errors
/// When `.gitattributes` can't be written.
pub fn ensure_merge_driver(paths: &Paths) -> Result<bool> {
    set_up_merge_driver(paths).map(|setup| setup.add_gitattributes)
}

/// [`ensure_merge_driver`]'s work, returning what it did: what [`merge_driver_setup`] decided beforehand.
///
/// # Errors
/// When `.gitattributes` can't be written.
pub fn set_up_merge_driver(paths: &Paths) -> Result<MergeDriverSetup> {
    let setup = merge_driver_setup(paths);
    let (git, root) = (&paths.git, &paths.root);
    if setup.register {
        for (key, value) in driver_config() {
            if git.ask(&["config", "--get", key], root).as_deref() != Some(value.as_str()) {
                let _ = git.ask(&["config", key, &value], root);
            }
        }
    }
    if !setup.add_gitattributes {
        return Ok(setup);
    }
    let attributes = paths.dir.join(".gitattributes");
    let text = std::fs::read_to_string(&attributes).unwrap_or_default();
    std::fs::create_dir_all(&paths.dir)
        .map_err(|e| Error::failed(format!("{}: {e}", paths.dir.shown())))?;
    let separator = if text.is_empty() || text.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    write(
        &attributes,
        &format!("{text}{separator}{GITATTRIBUTES_LINES}"),
    )?;
    stage(paths, &[&attributes]);
    Ok(setup)
}

/// In git: the driver set up, and `lines` in `.gitattributes`, those missing added (staged). Returns whether it changed.
fn ensure_lines(paths: &Paths, lines: &[&str]) -> Result<bool> {
    if !in_git(paths) {
        return Ok(false);
    }
    ensure_merge_driver(paths)?;
    let attributes = paths.dir.join(".gitattributes");
    let text = std::fs::read_to_string(&attributes)
        .map_err(|e| Error::failed(format!("{}: {e}", attributes.shown())))?;
    let missing: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|line| !text.lines().any(|l| l == *line))
        .collect();
    if missing.is_empty() {
        return Ok(false);
    }
    let separator = if text.ends_with('\n') { "" } else { "\n" };
    let text = format!("{text}{separator}{}\n", missing.join("\n"));
    write(&attributes, &text).map(|()| {
        stage(paths, &[&attributes]);
        true
    })
}

/// In git: the archive merges task by task too. Added when a project first archives, so projects that never do see no
/// change. Returns whether `.gitattributes` changed (staged).
///
/// # Errors
/// When `.gitattributes` can't be read or written.
pub fn ensure_archive_merge(paths: &Paths) -> Result<bool> {
    ensure_lines(paths, &[ARCHIVE_ATTRIBUTES_LINE])
}

/// In git: a review's `comments.md` and `review.md` merge by atm too (docs/code-review-design.md §4). Added when the
/// project opens its first review, so projects without reviews see no change. Returns whether `.gitattributes`
/// changed (staged).
///
/// # Errors
/// When `.gitattributes` can't be read or written.
pub fn ensure_review_merge(paths: &Paths) -> Result<bool> {
    ensure_lines(paths, &REVIEW_ATTRIBUTES_LINES)
}

/// In git: the inbox and its archive merge item by item (ATM-759). Added when the project's inbox is first written,
/// so projects without one see no change. Returns whether `.gitattributes` changed (staged).
///
/// # Errors
/// When `.gitattributes` can't be read or written.
pub fn ensure_inbox_merge(paths: &Paths) -> Result<bool> {
    ensure_lines(paths, &INBOX_ATTRIBUTES_LINES)
}

#[cfg(test)]
mod tests;

/// A folder and git, for real
#[cfg(test)]
mod integration_tests;
