//! What only the JSON-in-git store has (ADR-003 §4, `project.store_maintenance()`): its file locations, bringing an
//! old task folder up to date, the merge driver's setup, and a lock test hook. A store without such things has no
//! `StoreMaintenance`; the CLI's `atm db` group reaches these through it, never through atm-db.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use atm_common::{Clock, PathText, Processes, Result};
use atm_db::WorkspaceStore;
use atm_db::jsongit::paths::{DASHBOARD_FILE, Paths, find_paths, legacy_files};
use atm_db::jsongit::readme;
pub use atm_db::jsongit::readme::ReadmeState;
use atm_fs::git::Git;
use serde::Serialize;

use crate::project::ProjectRuntime;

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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct StoreSetup {
    /// Whether the project is in a git repository.
    pub git: bool,
    /// Whether the clone's git config gained the merge driver (it was missing, or pointed at another atm).
    pub driver_registered: bool,
    /// Whether `.gitattributes` gained the merge driver's line (staged).
    pub gitattributes_added: bool,
    /// Where the task folder's README stood before (written unless current, ATM-972); none without task data.
    pub readme: Option<ReadmeState>,
}

impl StoreSetup {
    fn of(setup: atm_db::jsongit::setup::MergeDriverSetup, readme: Option<ReadmeState>) -> Self {
        Self {
            git: setup.git,
            driver_registered: setup.register,
            gitattributes_added: setup.add_gitattributes,
            readme,
        }
    }
}

/// What `atm db migrate` did: its result, the same in words, and whether there is a task file now.
#[derive(Debug, Clone, PartialEq)]
pub struct Migration {
    /// What it did (see [`atm_db::jsongit::migrate::migrate`]).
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
    /// The store's operations for the project at or above `folder`, run in `runtime`: on its clock, among its
    /// processes (what migrate's cleanup asks and stops an old dashboard's server through), asking its git.
    #[must_use]
    pub fn of(folder: &Path, runtime: &dyn ProjectRuntime) -> Self {
        Self {
            root: folder.to_path_buf(),
            clock: Arc::clone(runtime.clock()),
            processes: Arc::clone(runtime.processes()),
            git: runtime.git().clone(),
        }
    }

    fn paths(&self) -> Result<Paths> {
        find_paths(&self.root, &self.git)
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
        let driver = atm_db::jsongit::setup::set_up_merge_driver(&paths)?;
        let readme = if paths.tasks.is_file() {
            let state = readme::ensure_readme(&paths.dir)?;
            if state != ReadmeState::Current {
                atm_db::jsongit::setup::stage(&paths, &[&paths.dir.join(readme::README_FILE)]);
            }
            Some(state)
        } else {
            None
        };
        Ok(StoreSetup::of(driver, readme))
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
            atm_db::jsongit::setup::merge_driver_setup(&paths),
            readme,
        ))
    }

    /// `atm db migrate` (and `atm service`, before it shows a project): bring the task folder up to date. With the
    /// workspaces `joining` (the project's runtime's, [`crate::project::ProjectRuntime::workspace_store`]), the
    /// project joins its default workspace too (every skill runs migrate first). Task IDs are left as they are: giving
    /// them keys is `atm project key set` ([`StoreMaintenance::migrate_to_keys`]).
    ///
    /// # Errors
    /// The task folder's checks, a file that can't be moved, read or written.
    pub fn migrate(&self, joining: Option<&dyn WorkspaceStore>) -> Result<Migration> {
        let paths = self.paths()?;
        let result = atm_db::jsongit::migrate::migrate(&paths, self.clock.now(), &*self.processes)?;
        let tasks_exists = paths.tasks.is_file();
        if let Some(store) = joining
            && tasks_exists
        {
            atm_db::registry::register(store, &paths.folder(), true)?;
        }
        let lines = atm_db::jsongit::migrate::describe_migration(&result, &paths);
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
        let Some(r) = atm_db::jsongit::migrate::migrate_to_keys(&paths)? else {
            return Ok(None);
        };
        let lines = atm_db::jsongit::migrate::describe_keys_migration(&r);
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
        let held = atm_db::jsongit::lock::lock(&dir, None)?;
        append(format!("acquire {}", std::process::id()))?;
        std::thread::sleep(std::time::Duration::from_secs_f64(seconds.max(0.0)));
        append(format!("release {}", std::process::id()))?;
        drop(held);
        Ok(())
    }
}

/// The task UUIDs on the project's base branch (`meta.workflow.base` of this branch's file, else the remote's default
/// branch), as `origin/<base>` has them in its task file and archive (ADR-009: a clash moves the task that isn't
/// there), asked of `git` in `here`, where git runs the merge driver (the working copy's top); none when git has no
/// such branch here.
fn tasks_on_base_branch(ours: &Path, here: &Path, git: Git) -> Vec<String> {
    let vcs = atm_vcs::GitVcs::with_git(here, git);
    let document = std::fs::read_to_string(ours)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    let branch = document
        .as_ref()
        .and_then(|d| d.pointer("/meta/workflow/base"))
        .and_then(serde_json::Value::as_str)
        .and_then(|base| atm_common::BranchName::parse(base).ok())
        .unwrap_or_else(|| vcs.default_base());
    ["tasks.json", "tasks-archive.json"]
        .iter()
        .flat_map(|file| {
            let relative = format!("{}/{file}", atm_common::TASK_DIR);
            ids_in(vcs.file_on_remote_branch(&branch, &relative).as_deref())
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

/// `atm db merge-driver` (git runs it, on three files, outside any opened project): merge the versions of a task file
/// task by task, or of a review's `comments.md` or `review.md` (by `path`, the file git merges; none from a driver
/// registered before reviews, which merged only task files), writing the result over `ours`; git run in `here` (where
/// git runs the driver) as `runtime` runs it. Returns the conflicts (this branch's version was kept for each).
///
/// # Errors
/// A version that isn't task data (or a review header), or a result that can't be written.
pub fn merge_versions(
    base: &Path,
    ours: &Path,
    theirs: &Path,
    path: Option<&str>,
    here: &Path,
    runtime: &dyn ProjectRuntime,
) -> Result<Vec<String>> {
    merge_versions_on(base, ours, theirs, path, || {
        tasks_on_base_branch(ours, here, runtime.git().clone())
    })
}

/// [`merge_versions`], the task UUIDs on the base branch from `on_base` (asked only for a task file).
fn merge_versions_on(
    base: &Path,
    ours: &Path,
    theirs: &Path,
    path: Option<&str>,
    on_base: impl FnOnce() -> Vec<String>,
) -> Result<Vec<String>> {
    let name = path.map(|p| p.rsplit('/').next().unwrap_or(p));
    // The inbox and its archive, item by item (ATM-759)
    if matches!(
        name,
        Some(atm_common::inbox::INBOX_FILE | atm_common::inbox::INBOX_ARCHIVE_FILE)
    ) {
        let read = |p: &Path| -> Result<serde_json::Value> {
            let text = std::fs::read_to_string(p).unwrap_or_default();
            if text.trim().is_empty() {
                return Ok(serde_json::json!(atm_common::inbox::Inbox::empty()));
            }
            serde_json::from_str(&text)
                .map_err(|e| atm_common::Error::failed(format!("{}: {e}", p.shown())))
        };
        // A number given on both branches is renumbered, not a conflict: the item says so (`renumbered_from`)
        let (merged, _renumbered) =
            atm_db::jsongit::inbox_merge::merge_inbox(&read(base)?, &read(ours)?, &read(theirs)?);
        atm_common::home::write_text_atomic(
            ours,
            &(atm_common::json_text::to_json(&merged) + "\n"),
        )
        .map_err(|e| atm_common::Error::failed(format!("{}: {e}", ours.shown())))?;
        return Ok(Vec::new());
    }
    if !matches!(name, Some("comments.md" | "review.md")) {
        // A number clash moves the task that isn't on the base branch (ADR-009), read from git
        let on_base = on_base();
        return atm_db::jsongit::merge::merge_files_with(base, ours, theirs, &|id| {
            on_base.iter().any(|known| known == id)
        });
    }
    let read = |p: &Path| {
        std::fs::read_to_string(p)
            .map_err(|e| atm_common::Error::failed(format!("{}: {e}", p.shown())))
    };
    // The base is empty when both branches added the file
    let (b, o, t) = (
        std::fs::read_to_string(base).unwrap_or_default(),
        read(ours)?,
        read(theirs)?,
    );
    let (text, conflicts) = if name == Some("comments.md") {
        atm_review::merge::merge_comments(&b, &o, &t)
    } else {
        (atm_review::merge::merge_review(&b, &o, &t)?, Vec::new())
    };
    atm_common::home::write_text_atomic(ours, &text)
        .map_err(|e| atm_common::Error::failed(format!("{}: {e}", ours.shown())))?;
    Ok(conflicts)
}

#[cfg(test)]
mod tests;
