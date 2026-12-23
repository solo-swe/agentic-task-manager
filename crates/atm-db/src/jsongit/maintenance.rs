//! What only the JSON-in-git store has (ADR-003 §4, atm-lib's `project.store_maintenance()`): its file locations,
//! bringing an old task folder up to date, the merge driver's setup, the merge of its task files and inbox, and a lock
//! test hook. A store without such things has no `StoreMaintenance`; atm-lib reaches these through it, naming no file.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use atm_common::{Clock, PathText, Processes, Result};
use serde::Serialize;

use super::hooks::RewriteHook;
use super::paths::{DASHBOARD_FILE, Paths, legacy_files, paths_at};
use super::setup::MergeDriverSetup;
use crate::git::Git;
use crate::readme::{self, ReadmeState};

/// The JSON-in-git store's own operations, for the project at `root`, at its clock's time.
#[derive(Clone)]
pub struct StoreMaintenance {
    root: PathBuf,
    clock: Arc<dyn Clock>,
    processes: Arc<dyn Processes>,
    git: Git,
}

impl std::fmt::Debug for StoreMaintenance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoreMaintenance")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

/// What `atm db init` set up in the store's working copy (or, planned, would set up). `--json` prints it as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StoreSetup {
    /// Whether the project is in a git repository.
    pub git: bool,
    /// Whether the clone's git config gained the merge driver (it was missing, or pointed at another atm).
    pub driver_registered: bool,
    /// Whether `.gitattributes` gained the merge driver's line (staged).
    pub gitattributes_added: bool,
    /// Where the task folder's README stood before (written unless current, ATM-972); none without task data.
    pub readme: Option<ReadmeState>,
    /// The rewrite hook (ADR-018 §4.6) as init found it (installed unless current, or another hook already kept);
    /// none outside git.
    pub rewrite_hook: Option<RewriteHook>,
}

impl StoreSetup {
    fn of(
        setup: MergeDriverSetup,
        readme: Option<ReadmeState>,
        rewrite_hook: Option<RewriteHook>,
    ) -> Self {
        Self {
            git: setup.git,
            driver_registered: setup.register,
            gitattributes_added: setup.add_gitattributes,
            readme,
            rewrite_hook,
        }
    }
}

/// What `atm db migrate` did: its result, the same in words, and whether there is a task file now.
#[derive(Debug, Clone, PartialEq)]
pub struct Migration {
    /// What it did (see [`super::migrate::migrate`]).
    pub result: serde_json::Map<String, serde_json::Value>,
    /// The same, a line each.
    pub lines: Vec<String>,
    /// Whether the project has a task file now.
    pub tasks_exists: bool,
}

/// Where a project's task files are (`atm project config`), each path as text. `--json` prints it as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskPaths {
    /// The project's root: the folder holding its task folder
    pub root: String,
    /// Its task folder
    pub dir: String,
    /// Its task file, there or not
    pub tasks: String,
    pub tasks_exists: bool,
    /// Where the old, file-based dashboard was written
    pub dashboard: String,
    /// A task file an older atm left elsewhere, which `atm db migrate` moves
    pub legacy: Option<LegacyTaskFile>,
}

/// A task file an older atm left outside the task folder, with its dashboard when one is beside it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LegacyTaskFile {
    pub tasks: String,
    pub dashboard: Option<String>,
}

impl TaskPaths {
    /// What `atm project config` says: a `name: path` line each, the legacy task file last when there is one.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let mut lines: Vec<String> = [
            ("root", &self.root),
            ("dir", &self.dir),
            ("tasks", &self.tasks),
            ("dashboard", &self.dashboard),
        ]
        .iter()
        .map(|(name, path)| format!("{name}: {path}"))
        .collect();
        lines.extend(self.legacy.iter().map(|l| format!("legacy: {}", l.tasks)));
        lines
    }
}

/// What the first task-keys migration did (ADR-007 §6): `--json` prints it as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeysMigration {
    /// The project's key the tasks' keys start with
    pub key: String,
    /// The old IDs' prefix, kept as an earlier one (`T`), when they had one
    pub old_prefix: Option<String>,
    /// How many tasks it numbered, the archived ones too
    pub tasks: usize,
    /// How many of them were archived
    pub archived: usize,
    /// The tasks whose old ID didn't give their number, and the number each got (their old ID stays an alias)
    pub renumbered: Vec<RenumberedTask>,
    /// The same in words, a line each; not served
    #[serde(skip)]
    pub lines: Vec<String>,
}

/// A task the keys migration numbered apart from its old ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenumberedTask {
    /// Its old ID
    pub from: String,
    pub number: u64,
}

impl StoreMaintenance {
    /// The store's operations for the project at `root`: on `clock`, among `processes` (what migrate's cleanup asks and
    /// stops an old dashboard's server through), asking `git`.
    #[must_use]
    pub fn new(
        root: &Path,
        clock: Arc<dyn Clock>,
        processes: Arc<dyn Processes>,
        git: Git,
    ) -> Self {
        Self {
            root: root.to_path_buf(),
            clock,
            processes,
            git,
        }
    }

    fn paths(&self) -> Result<Paths> {
        paths_at(&self.root, &self.git)
    }

    /// `atm project config`: where the task files are.
    ///
    /// # Errors
    /// The task folder's checks.
    pub fn task_paths(&self) -> Result<TaskPaths> {
        let paths = self.paths()?;
        let text = |p: &Path| p.shown();
        let legacy = legacy_files(&paths.root).map(|l| LegacyTaskFile {
            tasks: text(&l.tasks),
            dashboard: l.dashboard.as_deref().map(text),
        });
        Ok(TaskPaths {
            root: text(&paths.root),
            dir: text(&paths.dir),
            tasks: text(&paths.tasks),
            tasks_exists: paths.tasks.is_file(),
            dashboard: text(&paths.dir.join(DASHBOARD_FILE)),
            legacy,
        })
    }

    /// `atm db init`: in git, the merge driver for the task files (registered in the clone, `.gitattributes` staged).
    ///
    /// # Errors
    /// The task folder's checks, a `.gitattributes` that can't be written.
    pub fn set_up(&self) -> Result<StoreSetup> {
        let paths = self.paths()?;
        let driver = super::setup::set_up_merge_driver(&paths)?;
        let readme = if paths.tasks.is_file() {
            let state = readme::ensure_readme(&paths.dir)?;
            if state != ReadmeState::Current {
                super::setup::stage(&paths, &[&paths.dir.join(readme::README_FILE)]);
            }
            Some(state)
        } else {
            None
        };
        let hook = super::hooks::install_rewrite_hook(&paths)?;
        Ok(StoreSetup::of(driver, readme, hook))
    }

    /// `atm vcs hooks install rewrite`: the rewrite hook alone, installed again. What it found; none outside git.
    ///
    /// # Errors
    /// The task folder's checks, a hook that can't be written.
    pub fn install_rewrite_hook(&self) -> Result<Option<RewriteHook>> {
        super::hooks::install_rewrite_hook(&self.paths()?)
    }

    /// The rewrite hook as it is now (`atm doctor`); none outside git.
    ///
    /// # Errors
    /// The task folder's checks.
    pub fn rewrite_hook(&self) -> Result<Option<RewriteHook>> {
        Ok(super::hooks::rewrite_hook(&self.paths()?))
    }

    /// What [`StoreMaintenance::set_up`] would do now, changing nothing (`atm db init --dry-run`).
    ///
    /// # Errors
    /// The task folder's checks.
    pub fn set_up_plan(&self) -> Result<StoreSetup> {
        let paths = self.paths()?;
        let readme = paths
            .tasks
            .is_file()
            .then(|| readme::readme_state(&paths.dir));
        Ok(StoreSetup::of(
            super::setup::merge_driver_setup(&paths),
            readme,
            super::hooks::rewrite_hook(&paths),
        ))
    }

    /// The project's first review: its files merge by atm on branches too, `.gitattributes` gaining their line
    /// (staged with the review's folder, by whoever commits). Whether it was added.
    ///
    /// # Errors
    /// The task folder's checks, a `.gitattributes` that can't be written.
    pub fn track_reviews(&self) -> Result<bool> {
        super::setup::ensure_review_merge(&self.paths()?)
    }

    /// `atm db migrate` (and `atm service`, before it shows a project): bring the task folder up to date. Task IDs
    /// are left as they are: giving them keys is `atm project key set` ([`StoreMaintenance::migrate_to_keys`]).
    ///
    /// # Errors
    /// The task folder's checks, a file that can't be moved, read or written.
    pub fn migrate(&self) -> Result<Migration> {
        let paths = self.paths()?;
        let result = super::migrate::migrate(&paths, self.clock.now(), &*self.processes)?;
        let tasks_exists = paths.tasks.is_file();
        let lines = super::migrate::describe_migration(&result, &paths);
        Ok(Migration {
            result,
            lines,
            tasks_exists,
        })
    }

    /// The first task-keys migration (ADR-007 §6), which `atm project key set` runs on a project of IDs (`T-527`):
    /// every task stored by UUID, numbered, the references and claims rewritten, the files staged. None when the
    /// project has keys already.
    ///
    /// # Errors
    /// The task folder's checks, files that can't be read or written.
    pub fn migrate_to_keys(&self) -> Result<Option<KeysMigration>> {
        let paths = self.paths()?;
        let Some(r) = super::migrate::migrate_to_keys(&paths)? else {
            return Ok(None);
        };
        let lines = super::migrate::describe_keys_migration(&r);
        Ok(Some(KeysMigration {
            renumbered: r
                .renumbered
                .into_iter()
                .map(|(from, number)| RenumberedTask { from, number })
                .collect(),
            key: r.key,
            old_prefix: r.old_prefix,
            tasks: r.tasks,
            archived: r.archived,
            lines,
        }))
    }

    /// `atm _lock-test <seconds>`: hold the task folder's lock for `seconds`, logging `acquire <pid>` and
    /// `release <pid>` to `.lock-test.log` in it, so tests can check that two processes never hold it at once.
    ///
    /// # Errors
    /// When the lock can't be taken in time, or the log can't be written.
    pub fn hold_lock_for_test(&self, seconds: f64) -> Result<()> {
        use std::io::Write;
        let dir = self.paths()?.dir;
        let log = dir.join(".lock-test.log");
        let append = |line: String| -> Result<()> {
            let mut file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log)
                .map_err(|e| atm_common::Error::failed(format!("{}: {e}", log.shown())))?;
            writeln!(file, "{line}")
                .map_err(|e| atm_common::Error::failed(format!("{}: {e}", log.shown())))
        };
        let held = super::lock::lock(&dir, None)?;
        append(format!("acquire {}", std::process::id()))?;
        std::thread::sleep(std::time::Duration::from_secs_f64(seconds.max(0.0)));
        append(format!("release {}", std::process::id()))?;
        drop(held);
        Ok(())
    }
}

/// The merge driver on one of the store's task files, a collection's or its archive (the inbox's too, ADR-019): task
/// by task, a number clash moving the task not among `on_base`'s UUIDs (ADR-009). The result is written over `ours`;
/// returns the conflicts (this branch's version was kept for each).
///
/// # Errors
/// A version that isn't task data, or a result that can't be written.
pub fn merge_store_file(
    base: &Path,
    ours: &Path,
    theirs: &Path,
    on_base: impl FnOnce() -> Vec<String>,
) -> Result<Vec<String>> {
    let on_base = on_base();
    super::merge::merge_files_with(base, ours, theirs, &|id| {
        on_base.iter().any(|known| known == id)
    })
}

/// The task file and archive of the collection whose file git merges, `path` (ADR-019): the inbox's for one of its
/// files, the tasks' otherwise (and for a driver registered before reviews, which names no path).
fn collection_files(path: Option<&str>) -> [&'static str; 2] {
    use atm_common::inbox::{INBOX_ARCHIVE_FILE, INBOX_FILE};
    let name = path.map(|p| p.rsplit('/').next().unwrap_or(p));
    if matches!(name, Some(n) if n == INBOX_FILE || n == INBOX_ARCHIVE_FILE) {
        [INBOX_FILE, INBOX_ARCHIVE_FILE]
    } else {
        [atm_common::TASKS_FILE, atm_common::ARCHIVE_FILE]
    }
}

/// The task UUIDs on the project's base branch, for git's merge of the store file `path` (ADR-009: a clash moves the
/// task that isn't there): the branch `ours` names (`meta.workflow.base`), else `default_base`, and the merged
/// collection's task file and archive as `on_remote(branch, path in the project)` reads them there; none of a file it
/// can't read.
pub fn tasks_on_base_branch(
    ours: &Path,
    path: Option<&str>,
    default_base: impl FnOnce() -> atm_common::BranchName,
    on_remote: impl Fn(&atm_common::BranchName, &str) -> Option<String>,
) -> Vec<String> {
    let document = std::fs::read_to_string(ours)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    let branch = document
        .as_ref()
        .and_then(|d| d.pointer("/meta/workflow/base"))
        .and_then(serde_json::Value::as_str)
        .and_then(|base| atm_common::BranchName::parse(base).ok())
        .unwrap_or_else(default_base);
    collection_files(path)
        .iter()
        .flat_map(|file| {
            let relative = format!("{}/{file}", atm_common::TASK_DIR);
            ids_in(on_remote(&branch, &relative).as_deref())
        })
        .collect()
}

/// The task IDs a task file's `text` lists; none without one, or from one that isn't JSON.
fn ids_in(text: Option<&str>) -> Vec<String> {
    let document = text.and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok());
    document
        .as_ref()
        .and_then(|d| d["tasks"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|t| t.get("id").and_then(serde_json::Value::as_str))
        .map(String::from)
        .collect()
}

#[cfg(test)]
mod tests;
