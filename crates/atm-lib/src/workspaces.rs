//! Workspaces (ADR-003 §1): named lists of projects in atm's state folder, `default` always there. `Workspaces` is the
//! state folder's set of them and what was opened last; a `Workspace` is one list, with its projects' summaries,
//! worktrees and logos (what the dashboard's project list shows), search across them, and adding and removing
//! projects. A project whose files are broken is listed as missing, never breaking the list (F18).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use atm_common::home::state_dir;
use atm_common::time::format_iso;
use atm_common::{Error, Result};
use atm_db::registry::{
    DEFAULT_WORKSPACE, FileRegistry, move_workspace, ordered_workspace_ids, read_recent,
    write_recent,
};
use atm_db::{OnChange, Subscription};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::Project;
use crate::documents::{read_document, read_image};
use crate::foreign;
use crate::query::Filters;
use crate::settings::get_logo;
use crate::snapshot::{project_stamp, task_snapshot};
use crate::summary::project_summary;
use crate::worktrees::working_copies;
use crate::worktrees::worktree_copies;

/// Task data atm will read into memory to show (a big project's archive is a few MB).
pub const MAX_SERVED_BYTES: u64 = 100_000_000;
/// Characters of a search query that count.
pub const SEARCH_QUERY_CAP: usize = 200;
/// Task IDs per project in a search's answer.
pub const SEARCH_RESULTS_CAP: usize = 200;

/// The workspaces of a state folder. Each one is opened once and kept (with its summary cache) while it exists.
pub struct Workspaces {
    home: PathBuf,
    opened: Mutex<HashMap<String, Arc<Workspace>>>,
}

impl Workspaces {
    /// The workspaces of atm's state folder.
    #[must_use]
    pub fn open() -> Self {
        Self::at(&state_dir())
    }

    /// The workspaces of the state folder `home` (the server's, given on its command line).
    #[must_use]
    pub fn at(home: &Path) -> Self {
        Self {
            home: home.to_path_buf(),
            opened: Mutex::new(HashMap::new()),
        }
    }

    /// Their IDs, in the user's order (ATM-839): `default` first and the rest sorted, until they are moved.
    #[must_use]
    pub fn ids(&self) -> Vec<String> {
        ordered_workspace_ids(&self.home)
    }

    /// `{workspaces: [{id, projects: how many, name?, icon?, color?}], recent: the one opened last}`, in the user's
    /// order; `name`, `icon` and `color` only when set (ATM-839).
    #[must_use]
    pub fn summary(&self) -> Value {
        let list: Vec<Value> = self
            .ids()
            .iter()
            .filter_map(|id| self.get(id))
            .map(|w| {
                let mut entry = json!({"id": w.id(), "projects": w.entries().len()});
                for (field, value) in w.registry.look() {
                    entry[field] = value;
                }
                entry
            })
            .collect();
        json!({"workspaces": list, "recent": self.recent()})
    }

    /// Change how workspace `id` looks (ATM-839): each of `name`, `icon` (a Lucide name, ATM-885) and `color` (one of
    /// [`atm_db::registry::WORKSPACE_COLORS`]) given is set, or cleared when empty. `{workspace, name?, icon?, color?}`.
    ///
    /// # Errors
    /// No such workspace, a value that isn't one, the state folder's lock or the file.
    pub fn edit(
        &self,
        id: &str,
        name: Option<&str>,
        icon: Option<&str>,
        color: Option<&str>,
    ) -> Result<Value> {
        let look = FileRegistry::workspace(&self.home, id).edit_look(name, icon, color)?;
        let mut answer = json!({"workspace": id});
        for (field, value) in look {
            answer[field] = value;
        }
        Ok(answer)
    }

    /// Move workspace `id` just before `before`, or to the end without one (ATM-839): the order afterwards.
    ///
    /// # Errors
    /// No such workspace, `before` the workspace itself, the state folder's lock or the order's file.
    pub fn move_before(&self, id: &str, before: Option<&str>) -> Result<Vec<String>> {
        move_workspace(&self.home, id, before)
    }

    /// Workspace `id`, or `NotFound` (the app's and the routes' answer for one that isn't there).
    fn existing(&self, id: &str) -> Result<Arc<Workspace>> {
        self.get(id)
            .ok_or_else(|| Error::NotFound("unknown workspace".into()))
    }

    /// Make a workspace with its look (the app's `create_workspace`, the server's POST; ATM-840, ATM-841):
    /// `{workspace, created: true, name?, icon?, color?}`. A look atm refuses leaves no workspace behind.
    ///
    /// # Errors
    /// An ID that isn't one, one taken (`Conflict`), a look that isn't one, the state folder's lock or the file.
    pub fn create_with(&self, new: &NewWorkspace) -> Result<Value> {
        let id = new.id.as_str();
        if !self.create(id)? {
            return Err(Error::Conflict(format!(
                "there is a workspace {id} already"
            )));
        }
        let mut answer = json!({"workspace": id, "created": true});
        if new.name.is_some() || new.icon.is_some() || new.color.is_some() {
            match self.edit(
                id,
                new.name.as_deref(),
                new.icon.as_deref(),
                new.color.as_deref(),
            ) {
                Ok(set) => merge_into(&mut answer, &set),
                Err(error) => {
                    let _ = self.delete(id);
                    return Err(error);
                }
            }
        }
        Ok(answer)
    }

    /// Change workspace `id`'s look, its place, or both (the app's `edit_workspace`, the server's PATCH):
    /// `{workspace, name?, icon?, color?, order?: the order after the move}`.
    ///
    /// # Errors
    /// No such workspace, nothing to change, a look that isn't one, `before` the workspace itself or none, the state
    /// folder's lock or the files.
    pub fn change(&self, id: &str, change: &WorkspaceChange) -> Result<Value> {
        self.existing(id)?;
        let looks = change.name.is_some() || change.icon.is_some() || change.color.is_some();
        if !looks && change.order.is_none() {
            return Err(Error::Invalid(
                "say what to change: its name, icon, color or order".into(),
            ));
        }
        let mut answer = json!({"workspace": id});
        if looks {
            let set = self.edit(
                id,
                change.name.as_deref(),
                change.icon.as_deref(),
                change.color.as_deref(),
            )?;
            merge_into(&mut answer, &set);
        }
        if let Some(order) = &change.order {
            answer["order"] = json!(self.move_before(id, order.before.as_deref())?);
        }
        Ok(answer)
    }

    /// Remove project `project`, by its ID, from workspace `id` only; its folder and tasks stay: `{removed, damaged}`.
    ///
    /// # Errors
    /// No such workspace or project, the state folder's lock or the file.
    pub fn remove_listed_project(&self, id: &str, project: &str) -> Result<Value> {
        let found = self.existing(id)?;
        let entry = found.find(project).ok_or_else(|| {
            Error::NotFound(format!("no project {project} in the workspace {id}"))
        })?;
        found.remove_project(project, &folder(&entry))
    }

    /// Add to workspace `id` the project `project` of workspace `from` (ATM-840): a project atm knows, named by its ID
    /// there, never by a path. `{result, project, damaged}`, as [`Workspace::add_project`].
    ///
    /// # Errors
    /// No such workspace or project, a path for a project, the project's folder no longer a project, the state
    /// folder's lock or the file.
    pub fn add_known_project(&self, id: &str, from: &str, project: &str) -> Result<Value> {
        if project.contains(['/', '\\']) || project.starts_with('~') {
            return Err(Error::Invalid(format!(
                "{project}: a project is named by its ID, never by a path"
            )));
        }
        let to = self.existing(id)?;
        let entry = self.existing(from)?.find(project).ok_or_else(|| {
            Error::NotFound(format!("no project {project} in the workspace {from}"))
        })?;
        let path = folder(&entry);
        to.add_project(Some(&path.to_string_lossy()), &path)
    }

    /// Add to workspace `id` the project in `folder`, a folder the user picked in the app (ATM-840), checked as
    /// `atm db init` checks where it runs: an absolute path to a folder, its task folder neither a symlink nor leading
    /// outside the project (I6). A folder with no project yet answers `{result: "no_project", folder: the project's
    /// root}`, for the page to offer [`Self::set_up_folder`]; else `{result, project, damaged}`.
    ///
    /// # Errors
    /// No such workspace, not an absolute path to a folder, a symlinked task folder, a project that opted out of the
    /// dashboard, the state folder's lock or the file.
    pub fn add_folder(&self, id: &str, folder: &Path) -> Result<Value> {
        let to = self.existing(id)?;
        let root = project_folder(folder)?;
        if !has_task_file(&root) {
            return Ok(json!({"result": "no_project", "folder": root.to_string_lossy()}));
        }
        to.add_project(Some(&folder.to_string_lossy()), folder)
    }

    /// Set up a project in `folder` (`atm db init`'s work, the project named after its folder) and add it to workspace
    /// `id` only, the one the user added it to (ATM-840; unlike `atm db init`, it doesn't join `default` too): only
    /// after the page's confirmation, which names the folder. A folder with a project already is only added.
    /// `{result, project, damaged, set_up: whether it was set up here}`.
    ///
    /// # Errors
    /// As [`Self::add_folder`], and what setting it up refuses (a store or git error).
    pub fn set_up_folder(&self, id: &str, folder: &Path) -> Result<Value> {
        let to = self.existing(id)?;
        let root = project_folder(folder)?;
        let set_up = !has_task_file(&root);
        if set_up {
            let name = root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let mut meta = Map::new();
            meta.insert("project".into(), json!(name));
            crate::settings::set_up_project(&root, Some(&meta))?;
        }
        let mut added = to.add_project(Some(&root.to_string_lossy()), &root)?;
        added["set_up"] = json!(set_up);
        Ok(added)
    }

    /// The registered projects, in any workspace, whose short name (`meta.key`, ADR-007 §2) is `key` in any case, other
    /// than the one in `except`: `(workspace, project's name)`, for `atm project key set`'s warning. A project that
    /// can't be read is left out.
    #[must_use]
    pub fn key_users(&self, key: &str, except: &Path) -> Vec<(String, String)> {
        let except = std::fs::canonicalize(except).unwrap_or_else(|_| except.to_path_buf());
        let mut found = Vec::new();
        for id in self.ids() {
            let Some(workspace) = self.get(&id) else {
                continue;
            };
            for entry in workspace.entries() {
                let path = folder(&entry);
                if std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone()) == except {
                    continue;
                }
                let Ok(project) = Workspace::project_tolerant(&entry) else {
                    continue;
                };
                let Ok(document) = project.store().document() else {
                    continue;
                };
                if atm_common::keys::project_key(document)
                    .is_some_and(|k| k.eq_ignore_ascii_case(key))
                {
                    let name = entry
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or_else(|| entry["id"].as_str().unwrap_or_default());
                    found.push((id.clone(), name.to_string()));
                }
            }
        }
        found
    }

    /// The workspace `id`, if there is one.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<Arc<Workspace>> {
        let registry = FileRegistry::workspace(&self.home, id);
        if !atm_db::registry::valid_workspace_id(id) || !registry.exists() {
            return None;
        }
        let mut opened = self
            .opened
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Some(Arc::clone(
            opened
                .entry(id.to_string())
                .or_insert_with(|| Arc::new(Workspace::new(registry))),
        ))
    }

    /// Make workspace `id`, with no projects. Whether it was made (false: it was there already).
    ///
    /// # Errors
    /// An invalid ID, the state folder's lock or the file.
    pub fn create(&self, id: &str) -> Result<bool> {
        FileRegistry::workspace(&self.home, id).create()
    }

    /// Delete workspace `id`; its projects stay where they are, and in the other workspaces that list them.
    ///
    /// # Errors
    /// `default`, no such workspace, the state folder's lock or the file.
    pub fn delete(&self, id: &str) -> Result<()> {
        FileRegistry::workspace(&self.home, id).delete()?;
        self.forget(id);
        Ok(())
    }

    /// Rename workspace `id` to `new`; the last opened follows it.
    ///
    /// # Errors
    /// `default` on either side, an invalid or taken new ID, no such workspace, the state folder's lock or the file.
    pub fn rename(&self, id: &str, new: &str) -> Result<()> {
        FileRegistry::workspace(&self.home, id).rename(new)?;
        self.forget(id);
        if read_recent(&self.home)
            .get("workspace")
            .and_then(Value::as_str)
            == Some(id)
        {
            self.set_recent(new, None)?;
        }
        Ok(())
    }

    fn forget(&self, id: &str) {
        self.opened
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(id);
    }

    /// The `default` workspace, which every project atm meets joins.
    ///
    /// # Panics
    /// Never: `default` is always there.
    #[must_use]
    pub fn default_workspace(&self) -> Arc<Workspace> {
        self.get(DEFAULT_WORKSPACE)
            .expect("default is always there")
    }

    /// The workspace opened last, if it is still there; else `default`.
    #[must_use]
    pub fn recent(&self) -> String {
        read_recent(&self.home)
            .get("workspace")
            .and_then(Value::as_str)
            .filter(|id| self.get(id).is_some())
            .unwrap_or(DEFAULT_WORKSPACE)
            .to_string()
    }

    /// Workspace `id` was opened (in the dashboard or the app): remember it, writing only when it wasn't already the
    /// last opened, so a poll doesn't rewrite the file.
    ///
    /// # Errors
    /// The state folder's lock or `recent.json`.
    pub fn opened(&self, id: &str) -> Result<()> {
        let recent = read_recent(&self.home);
        if recent.get("workspace").and_then(Value::as_str) == Some(id) {
            return Ok(());
        }
        self.set_recent(id, None)
    }

    /// The project opened last in workspace `id`, if any.
    #[must_use]
    pub fn recent_project(&self, id: &str) -> Option<String> {
        read_recent(&self.home)
            .get("projects")
            .and_then(|p| p.get(id))
            .and_then(Value::as_str)
            .map(String::from)
    }

    /// Remember that workspace `id` was opened (and in it, `project`).
    ///
    /// # Errors
    /// The state folder's lock or `recent.json`.
    pub fn set_recent(&self, id: &str, project: Option<&str>) -> Result<()> {
        let mut recent = read_recent(&self.home);
        recent.insert("workspace".into(), json!(id));
        if let Some(project) = project {
            let projects = recent
                .entry("projects")
                .or_insert_with(|| Value::Object(Map::new()));
            if !projects.is_object() {
                *projects = Value::Object(Map::new());
            }
            projects[id] = json!(project);
        }
        write_recent(&self.home, &recent)
    }
}

/// One workspace: its list of projects, and each one's summary, computed again only when its task data or claims
/// changed, or the day did (the completions count by day), or a project its tasks depend on did (T-553).
pub struct Workspace {
    registry: FileRegistry,
    /// Where the time comes from: the day its summaries are counted by
    clock: std::sync::Arc<dyn atm_common::Clock>,
    summaries: Mutex<HashMap<String, SummaryRecord>>,
}

/// A project's summary, and what it was worked out from: the project's stamp, and the other projects its tasks
/// depend on, by ID, with their [`foreign::version`].
struct SummaryRecord {
    stamp: Value,
    others: Vec<String>,
    version: Value,
    summary: Value,
}

/// A workspace's projects as the dashboard lists them, read once: what the list depends on (`stamp`, for an `ETag`)
/// and, computed only when asked, the list itself.
pub struct Listing<'a> {
    workspace: &'a Workspace,
    entries: Vec<Value>,
    stamps: Vec<Option<Value>>,
    trees: Vec<Value>,
    logos: Vec<Option<(PathBuf, &'static str)>>,
    /// What the list depends on: the workspace's file, and each project's task data, claims, worktrees, logo and the
    /// day.
    pub stamp: Value,
}

impl Listing<'_> {
    /// Each project: `id`, `name`, `path`, `missing`, `summary`, `worktrees` and `logo` (its route, relative to the
    /// dashboard, when it has one).
    #[must_use]
    pub fn projects(&self) -> Vec<Value> {
        // The summaries side by side (ATM-776): a cold start works out every project's, the slowest alone the wait
        let indices: Vec<usize> = (0..self.entries.len()).collect();
        let summaries = par_map(&indices, |&i| {
            self.stamps[i]
                .as_ref()
                .map_or(Value::Null, |s| self.workspace.summary(&self.entries[i], s))
        });
        self.entries
            .iter()
            .zip(summaries)
            .zip(self.trees.iter().zip(&self.logos))
            .map(|((entry, summary), (tree, logo))| {
                let shown = !summary.is_null();
                json!({
                    "id": entry.get("id"),
                    "name": entry.get("name"),
                    "path": entry["path"],
                    "missing": !shown,
                    "summary": summary,
                    "worktrees": if shown { tree.clone() } else { json!([]) },
                    // Relative to the dashboard, like the project's files; a new one shows as a new ETag
                    "logo": (logo.is_some() && shown)
                        .then(|| self.workspace.logo_route(&atm_common::py::py_str_opt(entry.get("id")))),
                })
            })
            .collect()
    }
}

/// `f` of each of `items`, in their order, worked out on as many threads as the machine runs at once (ATM-776: a
/// workspace's projects are read side by side, not one after another). One item, or one core: on this thread.
pub(crate) fn par_map<T: Sync, U: Send>(items: &[T], f: impl Fn(&T) -> U + Sync) -> Vec<U> {
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    if items.len() < 2 || threads < 2 {
        return items.iter().map(f).collect();
    }
    let size = items.len().div_ceil(threads);
    let f = &f;
    std::thread::scope(|scope| {
        let parts: Vec<_> = items
            .chunks(size)
            .map(|part| scope.spawn(move || part.iter().map(f).collect::<Vec<U>>()))
            .collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    })
}

/// A full git object ID: 40 hex digits (SHA-1) or 64 (SHA-256), in lower case as git writes them. Anything shorter
/// could name another object later; a name (`HEAD`, a branch) moves; an expression (`HEAD~1`, `:/fix`) is git's to
/// work out. A file is read at a revision a page names only by one (ATM-671, audit H6), the REST routes and the app's
/// commands alike.
#[must_use]
pub fn is_object_id(revision: &str) -> bool {
    matches!(revision.len(), 40 | 64)
        && revision
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `revision` as a page may name one, or why not.
fn checked_revision(revision: &str) -> Result<()> {
    if is_object_id(revision) {
        Ok(())
    } else {
        Err(Error::Invalid(format!(
            "at={revision}: a revision is a full object ID"
        )))
    }
}

/// One of a workspace's projects, found by its ID with its data there: what each read about one project (the REST
/// API's routes, the app's commands) is answered from, so both answer the same.
pub struct Member {
    /// Its entry in the workspace (`id`, `name`, `path`, …).
    pub entry: Value,
    /// Its store's stamp (`{tasks, archive, claims, head, copies}`), for `ETag`s.
    pub stamp: Value,
}

impl Member {
    /// The project, opened.
    ///
    /// # Errors
    /// As [`Project::open`].
    pub fn project(&self) -> Result<Project> {
        Workspace::project(&self.entry)
    }

    /// The project, opened to act as the user at the machine (the app's and the browser's review requests, ATM-572):
    /// never an agent's identity, whatever environment the server runs in.
    ///
    /// # Errors
    /// As [`Project::open`].
    pub fn project_as_user(&self) -> Result<Project> {
        let root = folder(&self.entry);
        Ok(Project::open(&root)?.with_actor(Some(crate::actor::user_identity(&root))))
    }

    /// Its tasks the filters keep, each with its derived values, and in the same snapshot its meta and how big its
    /// task data is; read tolerantly (a malformed task file is shown with what is wrong with it, T-377).
    ///
    /// # Errors
    /// `TooLarge` for task data over [`MAX_SERVED_BYTES`]; a filter naming no such sprint or release; an unreadable
    /// task file.
    pub fn tasks(&self, filters: &Filters) -> Result<Value> {
        if too_large(&self.stamp) {
            return Err(Error::TooLarge(format!(
                "larger than {} MB",
                MAX_SERVED_BYTES / 1_000_000
            )));
        }
        task_snapshot(&Workspace::project_tolerant(&self.entry)?, filters)
    }

    /// Its stats, progress and forecast for `query`'s slice and period, now ([`crate::stats::project_stats`]); read
    /// tolerantly, as its tasks are.
    ///
    /// # Errors
    /// As [`Member::tasks`].
    pub fn stats(&self, query: &crate::stats::StatsQuery) -> Result<Value> {
        if too_large(&self.stamp) {
            return Err(Error::TooLarge(format!(
                "larger than {} MB",
                MAX_SERVED_BYTES / 1_000_000
            )));
        }
        let project = Workspace::project_tolerant(&self.entry)?;
        let now = project.now() * 1000;
        crate::stats::project_stats(&project, query, now)
    }

    /// What the other projects its tasks name are now ([`foreign::named_version`]): with [`Member::stamp`], what its
    /// task views depend on, for the tasks route's `ETag` (docs/cross-project-freshness-design.md §5.3 D). Null when
    /// it can't be opened.
    #[must_use]
    pub fn others_version(&self) -> Value {
        Workspace::project_tolerant(&self.entry).map_or(Value::Null, |p| foreign::named_version(&p))
    }

    /// The claims of all its worktrees held now, from the shared claims store: an expired lease is left out, by atm's
    /// clock (ATM-724).
    #[must_use]
    pub fn claims(&self) -> Vec<Value> {
        self.project()
            .map(|p| crate::query::held_claims(&p, p.now()))
            .unwrap_or_default()
    }

    /// Its working copies, main first, and the tasks that differ in the others.
    #[must_use]
    pub fn worktrees(&self) -> Vec<Value> {
        self.project()
            .map(|p| worktree_copies(&p))
            .unwrap_or_default()
    }

    /// Its logo's file and content type, if it has one.
    #[must_use]
    pub fn logo(&self) -> Option<(PathBuf, &'static str)> {
        Workspace::logo(&self.entry)
    }

    /// The document at `path` in its working copy, as the viewer shows it.
    ///
    /// # Errors
    /// A path that is malformed, not there, too large or one atm doesn't show.
    pub fn document(&self, path: &str) -> Result<Value> {
        read_document(self.project()?.vcs().as_ref(), path)
    }

    /// Its documents, for the Documents page (ATM-764, docs/documents-design.md §2–§3): its Markdown files where git
    /// has them, its submodules' too, those `query` names (titles and paths), at most 500.
    ///
    /// # Errors
    /// A project that can't be opened; a query longer than 200 characters.
    pub fn documents(&self, query: &str) -> Result<Value> {
        crate::documents::list_documents(self.project()?.vcs().as_ref(), query)
    }

    /// What its documents' listing is made from, for its `ETag` (none without git): the same while it is.
    ///
    /// # Errors
    /// A project that can't be opened.
    pub fn documents_stamp(&self) -> Result<Option<String>> {
        Ok(crate::documents::documents_stamp(
            self.project()?.vcs().as_ref(),
        ))
    }

    /// The document at `path` as the commit or tree `revision` has it (a review's round's side).
    ///
    /// # Errors
    /// As [`Member::document`], and a revision that isn't one, or doesn't have the file.
    pub fn document_at(&self, path: &str, revision: &str) -> Result<Value> {
        checked_revision(revision)?;
        crate::documents::read_document_at(self.project()?.vcs().as_ref(), revision, path)
    }

    /// Its reviews the query keeps, the latest activity first, which need the user.
    ///
    /// # Errors
    /// As [`crate::review_pages::list_reviews`].
    pub fn reviews(&self, query: &crate::review_pages::ReviewQuery) -> Result<Value> {
        crate::review_pages::list_reviews(&self.project_as_user()?, query)
    }

    /// A review's page for one view: round `round` (the latest when none), against round `against` when given.
    ///
    /// # Errors
    /// As [`crate::review_pages::review_page`].
    pub fn review(
        &self,
        review: &crate::reviews::ReviewRef,
        round: Option<u32>,
        against: Option<u32>,
    ) -> Result<Value> {
        crate::review_pages::review_page(&self.project_as_user()?, review, round, against)
    }

    /// What a live review's page of its working copy now is made from (ATM-607); none for any other page.
    ///
    /// # Errors
    /// As [`crate::review_pages::live_page_stamp`].
    pub fn live_review_stamp(
        &self,
        review: &crate::reviews::ReviewRef,
        round: Option<u32>,
        against: Option<u32>,
    ) -> Result<Option<Value>> {
        crate::review_pages::live_page_stamp(&self.project_as_user()?, review, round, against)
    }

    /// The image at `path` in its working copy, and its content type.
    ///
    /// # Errors
    /// As [`Member::document`], and a file that isn't an image.
    pub fn image(&self, path: &str) -> Result<(Vec<u8>, &'static str)> {
        read_image(self.project()?.vcs().as_ref(), path)
    }

    /// The image at `path` as the commit or tree `revision` has it, and its content type (a review's image file, its
    /// sides, ATM-689).
    ///
    /// # Errors
    /// As [`Member::document_at`], and a file that isn't an image.
    pub fn image_at(&self, path: &str, revision: &str) -> Result<(Vec<u8>, &'static str)> {
        checked_revision(revision)?;
        crate::documents::read_image_at(self.project()?.vcs().as_ref(), revision, path)
    }

    /// Be told when its data changes (its store's subscription), until the subscription is dropped. `on_change` runs
    /// on the store's thread.
    ///
    /// # Errors
    /// As [`Project::open`]; a store that can't be watched.
    pub fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        // Only what the page shows changing (ATM-767): a lease renewed alone tells nothing
        let shown = crate::shown::on_shown_change(folder(&self.entry), on_change);
        self.project()?.store().subscribe(shown)
    }

    /// Be told when its working copy changes as a live review shows it (ATM-607), until the subscription is dropped.
    ///
    /// # Errors
    /// As [`crate::reviews::subscribe_working_copy`].
    pub fn subscribe_working_copy(&self, on_change: OnChange) -> Result<Subscription> {
        crate::reviews::subscribe_working_copy(&self.project()?, on_change)
    }
}

/// A new workspace (the server's POST body; the app's `create_workspace`): its ID and, when given, its look.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewWorkspace {
    /// Its ID, a file name.
    pub id: String,
    /// The name it shows.
    #[serde(default)]
    pub name: Option<String>,
    /// One of the workspace icons, a Lucide name (ATM-885).
    #[serde(default)]
    pub icon: Option<String>,
    /// One of the project colors.
    #[serde(default)]
    pub color: Option<String>,
}

/// A workspace's change (the server's PATCH body; the app's `edit_workspace`): each of its look given is set, an
/// empty one cleared; `order` moves it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WorkspaceChange {
    /// The name it shows.
    pub name: Option<String>,
    /// One of the workspace icons, a Lucide name (ATM-885).
    pub icon: Option<String>,
    /// One of the project colors.
    pub color: Option<String>,
    /// Where it moves to.
    pub order: Option<WorkspaceOrder>,
}

/// Where a workspace moves to: just before `before`, or to the end without one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WorkspaceOrder {
    /// The workspace it goes before.
    pub before: Option<String>,
}

/// A project atm knows, joining a workspace (the server's POST body): its ID in the workspace that lists it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KnownProject {
    /// The workspace that lists it.
    pub workspace: String,
    /// Its ID there.
    pub project: String,
}

/// `more`'s fields into `answer`.
fn merge_into(answer: &mut Value, more: &Value) {
    if let (Some(to), Some(from)) = (answer.as_object_mut(), more.as_object()) {
        to.extend(from.iter().map(|(k, v)| (k.clone(), v.clone())));
    }
}

/// The project's root for a folder the user picked (ATM-840): it must be an absolute path to a folder, and its task
/// folder neither a symlink nor leading outside the project (I6), as `atm db init` checks where it runs.
fn project_folder(folder: &Path) -> Result<PathBuf> {
    if !folder.is_absolute() || !folder.is_dir() {
        return Err(Error::Invalid(format!(
            "{}: not a folder",
            folder.to_string_lossy()
        )));
    }
    Ok(atm_db::jsongit::paths::find_paths(folder)?.root)
}

/// Whether the project at `root` has its task file, there or in its main worktree.
fn has_task_file(root: &Path) -> bool {
    let tasks = |r: &Path| r.join(atm_common::TASK_DIR).join(atm_common::TASKS_FILE);
    tasks(root).is_file() || tasks(&atm_db::jsongit::paths::main_worktree(root)).is_file()
}

/// A project entry's folder.
#[must_use]
pub fn folder(entry: &Value) -> PathBuf {
    PathBuf::from(entry["path"].as_str().unwrap_or_default())
}

/// What the summary depends on: the task data, the claims, the day (`now`'s), the checked-out branch (on the card),
/// the reviews and the inbox (its open items, ATM-761).
fn summary_stamp(stamp: &Value, now: i64) -> Value {
    json!([
        stamp["tasks"],
        stamp["claims"],
        &format_iso(now)[..10],
        stamp["head"],
        stamp["reviews"],
        stamp["inbox"]
    ])
}

/// `[size, nanosecond mtime]` of a file, null if it doesn't exist.
#[must_use]
pub fn file_stamp(path: &Path) -> Value {
    let Ok(meta) = std::fs::metadata(path) else {
        return Value::Null;
    };
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    json!([meta.len(), mtime.to_string()])
}

/// Whether a project's task data (by its store stamp) is too large to read in to show.
#[must_use]
pub fn too_large(stamp: &Value) -> bool {
    stamp["tasks"][0]
        .as_u64()
        .is_some_and(|size| size > MAX_SERVED_BYTES)
}

impl Workspace {
    fn new(registry: FileRegistry) -> Self {
        Self {
            registry,
            clock: std::sync::Arc::new(atm_common::SystemClock),
            summaries: Mutex::new(HashMap::new()),
        }
    }

    /// Its ID.
    #[must_use]
    pub fn id(&self) -> &str {
        self.registry.id()
    }

    /// Where its project `id`'s logo is served, relative to the dashboard: `p/<id>/logo` in `default` (the v1
    /// address), `api/v2/workspaces/<w>/projects/<id>/logo` in another.
    #[must_use]
    pub fn logo_route(&self, id: &str) -> String {
        if self.id() == DEFAULT_WORKSPACE {
            format!("p/{id}/logo")
        } else {
            format!("api/v2/workspaces/{}/projects/{id}/logo", self.id())
        }
    }

    /// Its projects' entries as its file has them now (read without the lock, on every request).
    #[must_use]
    pub fn entries(&self) -> Vec<Value> {
        self.registry.entries()
    }

    /// Its projects as its file lists them, each with `missing` (no readable task file there now): `{id, name, path,
    /// missing, …}`. For the Workspaces screen (ATM-844), which lists any workspace's projects: read without the lock,
    /// never writing, and not opening it (no `recent.json`), unlike [`Self::listing`]'s readers.
    #[must_use]
    pub fn members(&self) -> Vec<Value> {
        self.entries()
            .into_iter()
            .map(|mut entry| {
                entry["missing"] = json!(atm_db::registry::is_missing(&entry));
                entry
            })
            .collect()
    }

    /// Its file's stamp: it changes when the list does.
    #[must_use]
    pub fn stamp(&self) -> Value {
        self.registry.stamp()
    }

    /// The entry of its project `id`.
    #[must_use]
    pub fn find(&self, id: &str) -> Option<Value> {
        self.entries()
            .into_iter()
            .find(|e| e.get("id").and_then(Value::as_str) == Some(id))
    }

    /// The project of `entry`.
    ///
    /// # Errors
    /// As [`Project::open`].
    pub fn project(entry: &Value) -> Result<Project> {
        Project::open(&folder(entry))
    }

    /// The project of `entry`, read tolerantly (to show it).
    ///
    /// # Errors
    /// As [`Project::open_tolerant`].
    pub fn project_tolerant(entry: &Value) -> Result<Project> {
        Project::open_tolerant(&folder(entry))
    }

    /// The project's store stamp (`{tasks, archive, claims, head, copies}`) and its reviews' (`reviews`, ATM-606: what
    /// waits on the user is in its summary), or none when it is missing or refused.
    #[must_use]
    pub fn data_stamp(entry: &Value) -> Option<Value> {
        let project = Self::project(entry).ok()?;
        let mut stamp = project_stamp(&project);
        if stamp["tasks"].is_null() {
            return None;
        }
        if let Some(map) = stamp.as_object_mut() {
            map.insert(
                "reviews".into(),
                crate::review_pages::reviews_stamp(&project),
            );
        }
        Some(stamp)
    }

    /// The file and content type of a project's logo (`meta.logo`, or one found), if it has one.
    #[must_use]
    pub fn logo(entry: &Value) -> Option<(PathBuf, &'static str)> {
        let project = Self::project_tolerant(entry).ok()?;
        let (found, _) = get_logo(&project).ok()?;
        found.map(|logo| (logo.file, logo.content_type))
    }

    /// Its project `id`, there and readable: where a request about one project starts.
    ///
    /// # Errors
    /// `NotFound`: "unknown project" when it has no such project, "not found" when the project's task data is missing
    /// or refused.
    pub fn member(&self, id: &str) -> Result<Member> {
        let entry = self
            .find(id)
            .ok_or_else(|| Error::NotFound("unknown project".into()))?;
        let stamp = Self::data_stamp(&entry).ok_or_else(|| Error::NotFound("not found".into()))?;
        Ok(Member { entry, stamp })
    }

    /// Be told when it changes, until the subscription is dropped: its list (and the list of workspaces), and the data
    /// of each project it lists now that can be opened, their subscriptions merged. `on_change` runs on the stores'
    /// threads, and atm-lib holds no lock while it runs.
    ///
    /// # Errors
    /// Its list or a project's store can't be watched.
    pub fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        let mut parts = Vec::new();
        for entry in self.entries() {
            if let Ok(project) = Self::project(&entry) {
                // Only what the page shows changing (ATM-767): a lease renewed alone tells nothing
                let shown = crate::shown::on_shown_change(folder(&entry), Arc::clone(&on_change));
                parts.push(project.store().subscribe(shown)?);
                // Its reviews too, when it has some (ATM-606: what waits on the user is in its summary); a project
                // without a reviews folder isn't given one
                let has_reviews = project
                    .root()
                    .is_some_and(|r| r.join(atm_common::TASK_DIR).join("reviews").is_dir());
                if has_reviews && let Ok(store) = crate::reviews::store(&project) {
                    use crate::reviews::ReviewStore as _;
                    parts.push(store.subscribe(Arc::clone(&on_change))?);
                }
            }
        }
        parts.push(self.registry.subscribe(on_change)?);
        Ok(Subscription::merged(parts))
    }

    fn summary(&self, entry: &Value, stamp: &Value) -> Value {
        let key = entry["path"].as_str().unwrap_or_default().to_string();
        // The cache is held only to look and to keep, never while a summary is worked out: the projects' summaries are
        // worked out side by side (ATM-776, Listing::projects)
        {
            let cache = self
                .summaries
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(cached) = cache.get(&key)
                && cached.stamp == *stamp
                && foreign::version(&cached.others) == cached.version
            {
                return cached.summary.clone();
            }
        }
        // An unreadable tasks.json or an unusable vocabulary: listed as missing
        let project = Self::project(entry);
        let others = project
            .as_ref()
            .map(foreign::referenced)
            .unwrap_or_default();
        // Before the summary, so a change in another project meanwhile is seen on the next use
        let version = foreign::version(&others);
        let summary = project
            .and_then(|p| project_summary(&p))
            .unwrap_or(Value::Null);
        self.summaries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(
                key,
                SummaryRecord {
                    stamp: stamp.clone(),
                    others,
                    version,
                    summary: summary.clone(),
                },
            );
        summary
    }

    /// Its projects, as the dashboard lists them (see [`Listing`]).
    #[must_use]
    pub fn listing(&self) -> Listing<'_> {
        let entries = self.entries();
        let now = self.clock.now();
        // Each project's parts read side by side (ATM-776): its stamp and, when it has data, its working copies, its
        // logo and the other projects its tasks name (their summaries, waiting and next, show them)
        let read = par_map(&entries, |e| {
            let Some(stamp) = Self::data_stamp(e).map(|s| summary_stamp(&s, now)) else {
                return (
                    None,
                    Value::Array(Vec::new()),
                    None,
                    Value::Null,
                    Value::Null,
                );
            };
            let project = Self::project(e).ok();
            let tree = Value::Array(project.as_ref().map(working_copies).unwrap_or_default());
            let logo = Self::logo(e);
            let logo_stamp = logo
                .as_ref()
                .map_or(Value::Null, |(file, _)| file_stamp(file));
            let other = project.as_ref().map_or(Value::Null, foreign::named_version);
            (Some(stamp), tree, logo, logo_stamp, other)
        });
        let mut stamps = Vec::with_capacity(read.len());
        let mut trees = Vec::with_capacity(read.len());
        let mut logos = Vec::with_capacity(read.len());
        let mut logo_stamps = Vec::with_capacity(read.len());
        let mut others = Vec::with_capacity(read.len());
        for (stamp, tree, logo, logo_stamp, other) in read {
            stamps.push(stamp);
            trees.push(tree);
            logos.push(logo);
            logo_stamps.push(logo_stamp);
            others.push(other);
        }
        let stamp = json!([self.stamp(), stamps, trees, logo_stamps, others]);
        Listing {
            workspace: self,
            entries,
            stamps,
            trees,
            logos,
            stamp,
        }
    }

    /// Per project, the IDs of the working tasks (not the archive) in which every word of `query` appears,
    /// case-insensitively (the project's name counts as part of every task's text); at most
    /// [`SEARCH_RESULTS_CAP`] each, and only the first [`SEARCH_QUERY_CAP`] characters of the query count. Projects
    /// that are missing, broken or too large are left out.
    #[must_use]
    pub fn search(&self, query: &str) -> Map<String, Value> {
        let q: String = query.chars().take(SEARCH_QUERY_CAP).collect();
        let mut results = Map::new();
        if q.split_whitespace().next().is_none() {
            return results;
        }
        for entry in self.entries() {
            let Some(stamp) = Self::data_stamp(&entry) else {
                continue;
            };
            if too_large(&stamp) {
                continue;
            }
            let name = entry
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let ids = Self::project(&entry)
                .and_then(|p| crate::query::search_tasks(&p, &q, name))
                .unwrap_or_default();
            if !ids.is_empty() {
                let id = atm_common::py::py_str_opt(entry.get("id"));
                results.insert(
                    id,
                    json!(ids.into_iter().take(SEARCH_RESULTS_CAP).collect::<Vec<_>>()),
                );
            }
        }
        results
    }

    /// `{projects: the entries, each with missing, damaged}`.
    ///
    /// # Errors
    /// The state folder's lock or the workspace's file.
    pub fn list_projects(&self) -> Result<Value> {
        self.registry.list_projects()
    }

    /// Add the project at `target` (a folder in it; `cwd` when none): `{result, project, damaged}`.
    ///
    /// # Errors
    /// Not a folder, no task file there, a project that opted out of the dashboard, the lock or the file.
    pub fn add_project(&self, target: Option<&str>, cwd: &Path) -> Result<Value> {
        self.registry.add_project(target, cwd)
    }

    /// Remove the project with the ID or path `target`: `{removed, damaged}`.
    ///
    /// # Errors
    /// No such project, the lock or the file.
    pub fn remove_project(&self, target: &str, cwd: &Path) -> Result<Value> {
        self.registry.remove_project(target, cwd)
    }

    /// Remove the projects whose task folder is gone: `{removed, damaged}`.
    ///
    /// # Errors
    /// The lock or the file.
    pub fn prune(&self) -> Result<Value> {
        self.registry.prune()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn par_map_keeps_the_order_for_none_one_and_more_than_the_threads() {
        let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        for n in [0, 1, 2, threads, threads * 3 + 1] {
            let items: Vec<usize> = (0..n).collect();
            let doubled = par_map(&items, |i| i * 2);
            assert_eq!(
                doubled,
                (0..n).map(|i| i * 2).collect::<Vec<_>>(),
                "{n} items"
            );
        }
    }

    #[test]
    fn par_map_passes_a_panic_on_to_its_caller() {
        let items: Vec<usize> = (0..8).collect();
        let result = std::panic::catch_unwind(|| {
            par_map(&items, |&i| {
                assert!(i != 5, "item five");
                i
            })
        });
        assert!(result.is_err());
    }

    #[test]
    fn task_data_is_too_large_to_show_only_past_the_limit() {
        for (stamp, expected) in [
            (json!({"tasks": [MAX_SERVED_BYTES, "1"]}), false),
            (json!({"tasks": [MAX_SERVED_BYTES + 1, "1"]}), true),
            (json!({"tasks": null}), false),
            (json!({}), false),
            (json!({"tasks": ["big", "1"]}), false),
        ] {
            assert_eq!(too_large(&stamp), expected, "{stamp}");
        }
    }
}

/// Workspaces and their projects in a state folder of their own, for real
#[cfg(test)]
mod integration_tests {
    use super::*;

    fn state(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("atm-lib-ws-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn default_is_always_there_and_others_once_made() {
        let home = state("ids");
        let workspaces = Workspaces::at(&home);
        assert_eq!(workspaces.ids(), vec!["default".to_string()]);
        assert!(workspaces.get("default").is_some() && workspaces.get("work").is_none());
        assert!(FileRegistry::workspace(&home, "work").create().unwrap());
        assert!(!FileRegistry::workspace(&home, "work").create().unwrap());
        assert!(FileRegistry::workspace(&home, "../x").create().is_err());
        assert_eq!(workspaces.ids(), vec!["default".to_string(), "work".into()]);
        assert_eq!(workspaces.get("work").unwrap().id(), "work");
        assert!(workspaces.get("..").is_none());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn workspaces_are_made_renamed_and_deleted_but_default_stays() {
        let home = state("manage");
        let workspaces = Workspaces::at(&home);
        assert!(workspaces.create("work").unwrap());
        workspaces.opened("work").unwrap();
        workspaces.rename("work", "client").unwrap();
        assert_eq!(
            workspaces.ids(),
            vec!["default".to_string(), "client".into()]
        );
        assert_eq!(workspaces.recent(), "client");
        assert!(workspaces.get("work").is_none());
        assert!(matches!(
            workspaces.rename("client", "default"),
            Err(Error::Refused(_))
        ));
        assert!(matches!(
            workspaces.rename("default", "x"),
            Err(Error::Refused(_))
        ));
        assert!(matches!(
            workspaces.rename("nope", "x"),
            Err(Error::NotFound(_))
        ));
        assert!(workspaces.create("other").unwrap());
        assert!(matches!(
            workspaces.rename("client", "other"),
            Err(Error::Invalid(_))
        ));
        assert!(matches!(
            workspaces.rename("client", "../x"),
            Err(Error::Invalid(_))
        ));
        assert!(matches!(
            workspaces.delete("default"),
            Err(Error::Refused(_))
        ));
        workspaces.delete("client").unwrap();
        assert!(matches!(
            workspaces.delete("client"),
            Err(Error::NotFound(_))
        ));
        assert_eq!(workspaces.recent(), "default");
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn the_recent_workspace_falls_back_to_default() {
        let home = state("recent");
        let workspaces = Workspaces::at(&home);
        assert_eq!(workspaces.recent(), "default");
        workspaces.set_recent("gone", Some("p1")).unwrap();
        assert_eq!(workspaces.recent(), "default");
        assert_eq!(workspaces.recent_project("gone").as_deref(), Some("p1"));
        FileRegistry::workspace(&home, "work").create().unwrap();
        workspaces.set_recent("work", None).unwrap();
        assert_eq!(workspaces.recent(), "work");
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_missing_project_is_listed_as_missing_and_never_searched() {
        let home = state("missing");
        let registry = serde_json::json!({"version": 1, "projects": [
            {"id": "gone", "name": "Gone", "path": home.join("nowhere").to_string_lossy()}
        ]});
        std::fs::create_dir_all(home.join("workspaces")).unwrap();
        std::fs::write(home.join("workspaces/default.json"), registry.to_string()).unwrap();
        let workspace = Workspaces::at(&home).default_workspace();
        let listing = workspace.listing();
        let projects = listing.projects();
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0]["missing"], json!(true));
        assert_eq!(projects[0]["worktrees"], json!([]));
        assert!(workspace.search("anything").is_empty());
        assert!(workspace.find("gone").is_some() && workspace.find("x").is_none());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_listing_of_several_projects_read_side_by_side_keeps_each_ones_parts_with_it() {
        let home = state("several");
        let mut entries = Vec::new();
        // Project i has i + 1 tasks; the third is missing
        for i in 0..5usize {
            let folder = home.join(format!("p{i}"));
            if i != 2 {
                let tasks: Vec<Value> = (0..=i)
                    .map(|t| json!({"id": format!("T-{}", t + 1), "name": format!("Task {t}")}))
                    .collect();
                let file = folder.join(atm_common::TASK_DIR).join("tasks.json");
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(
                    &file,
                    json!({"meta": {"id": format!("p{i}")}, "tasks": tasks}).to_string(),
                )
                .unwrap();
            }
            entries.push(json!({"id": format!("p{i}"), "name": format!("P{i}"), "path": folder.to_string_lossy()}));
        }
        std::fs::create_dir_all(home.join("workspaces")).unwrap();
        std::fs::write(
            home.join("workspaces/default.json"),
            json!({"version": 1, "projects": entries}).to_string(),
        )
        .unwrap();
        let workspace = Workspaces::at(&home).default_workspace();
        let projects = workspace.listing().projects();
        let seen: Vec<(Value, Value, Value)> = projects
            .iter()
            .map(|p| {
                (
                    p["id"].clone(),
                    p["missing"].clone(),
                    p["summary"]["total"].clone(),
                )
            })
            .collect();
        assert_eq!(
            seen,
            vec![
                (json!("p0"), json!(false), json!(1)),
                (json!("p1"), json!(false), json!(2)),
                (json!("p2"), json!(true), Value::Null),
                (json!("p3"), json!(false), json!(4)),
                (json!("p4"), json!(false), json!(5)),
            ]
        );
        // Asked again with nothing changed: the same list, from the summaries kept
        assert_eq!(workspace.listing().projects(), projects);
        std::fs::remove_dir_all(&home).unwrap();
    }

    /// A folder with a project in it, `{meta: {id, project}}` and no tasks, not in git.
    fn a_project(home: &Path, name: &str) -> PathBuf {
        let folder = home.join(name);
        let file = folder.join(atm_common::TASK_DIR).join("tasks.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(
            &file,
            json!({"meta": {"id": format!("{name}-id"), "project": name}, "tasks": []}).to_string(),
        )
        .unwrap();
        folder
    }

    fn ids_in(workspace: &Workspace) -> Vec<String> {
        workspace
            .entries()
            .iter()
            .filter_map(|e| e["id"].as_str().map(String::from))
            .collect()
    }

    /// ATM-840: a project atm knows joins another workspace by its ID there; an unknown workspace or project is refused
    #[test]
    fn a_known_project_joins_another_workspace_by_its_id() {
        let home = state("known");
        let workspaces = Workspaces::at(&home);
        let app = a_project(&home, "app");
        workspaces
            .default_workspace()
            .add_project(Some(&app.to_string_lossy()), &home)
            .unwrap();
        workspaces.create("work").unwrap();
        let added = workspaces
            .add_known_project("work", "default", "app-id")
            .unwrap();
        assert_eq!(added["result"], json!("added"), "{added}");
        assert_eq!(ids_in(&workspaces.get("work").unwrap()), vec!["app-id"]);
        // Again: already there
        let again = workspaces
            .add_known_project("work", "default", "app-id")
            .unwrap();
        assert_ne!(again["result"], json!("added"), "{again}");
        assert_eq!(ids_in(&workspaces.get("work").unwrap()), vec!["app-id"]);
        // A path for a project is never taken (ATM-841)
        for path in ["/Users/ana/app", "../app", "~/app", "C:\\app"] {
            assert!(
                matches!(
                    workspaces.add_known_project("work", "default", path),
                    Err(Error::Invalid(_))
                ),
                "{path}"
            );
        }
        for (to, from, project) in [
            ("nope", "default", "app-id"),
            ("work", "nope", "app-id"),
            ("work", "default", "nope"),
        ] {
            assert!(
                matches!(
                    workspaces.add_known_project(to, from, project),
                    Err(Error::NotFound(_))
                ),
                "{to} {from} {project}"
            );
        }
        std::fs::remove_dir_all(&home).unwrap();
    }

    /// ATM-840, ATM-841: a workspace made with its look (none left behind when the look is refused, a taken ID a
    /// conflict), changed in look and place (nothing to change, an unknown one, refused), a listed project removed by
    /// its ID
    #[test]
    fn a_workspace_is_made_with_its_look_changed_and_loses_a_project_by_its_id() {
        let home = state("look");
        let workspaces = Workspaces::at(&home);
        let new = |id: &str, color: Option<&str>| NewWorkspace {
            id: id.into(),
            name: Some("Home".into()),
            icon: Some("house".into()),
            color: color.map(String::from),
        };
        assert_eq!(
            workspaces.create_with(&new("home", Some("green"))).unwrap(),
            json!({"workspace": "home", "created": true, "name": "Home", "icon": "house", "color": "green"})
        );
        assert!(matches!(
            workspaces.create_with(&new("home", None)),
            Err(Error::Conflict(_))
        ));
        assert!(workspaces.create_with(&new("odd", Some("teal"))).is_err());
        assert!(workspaces.get("odd").is_none(), "no workspace left behind");
        // Its look and place
        let moved = workspaces
            .change(
                "home",
                &WorkspaceChange {
                    color: Some(String::new()),
                    order: Some(WorkspaceOrder {
                        before: Some("default".into()),
                    }),
                    ..WorkspaceChange::default()
                },
            )
            .unwrap();
        assert_eq!(moved["order"], json!(["home", "default"]), "{moved}");
        assert_eq!(moved.get("color"), None, "{moved}");
        for (id, change) in [
            ("home", WorkspaceChange::default()),
            (
                "nope",
                WorkspaceChange {
                    name: Some("N".into()),
                    ..WorkspaceChange::default()
                },
            ),
        ] {
            assert!(workspaces.change(id, &change).is_err(), "{id}");
        }
        // A listed project removed by its ID; an unknown one, or an unknown workspace, refused
        let app = a_project(&home, "app");
        workspaces.add_folder("home", &app).unwrap();
        assert_eq!(ids_in(&workspaces.get("home").unwrap()), vec!["app-id"]);
        let removed = workspaces.remove_listed_project("home", "app-id").unwrap();
        assert_eq!(removed["removed"]["id"], json!("app-id"));
        assert_eq!(
            ids_in(&workspaces.get("home").unwrap()),
            Vec::<String>::new()
        );
        for (w, p) in [("home", "app-id"), ("nope", "app-id")] {
            assert!(matches!(
                workspaces.remove_listed_project(w, p),
                Err(Error::NotFound(_))
            ));
        }
        std::fs::remove_dir_all(&home).unwrap();
    }

    /// ATM-840: a folder the user picked joins with its project; one without a project says so and is added only once
    /// set up there, named after its folder, in that workspace only (not `default` too); a folder already set up is
    /// only added
    #[test]
    fn a_picked_folder_joins_or_says_it_has_no_project_until_set_up() {
        let home = state("folder");
        let workspaces = Workspaces::at(&home);
        workspaces.create("work").unwrap();
        let app = a_project(&home, "app");
        let added = workspaces.add_folder("work", &app).unwrap();
        assert_eq!(added["result"], json!("added"), "{added}");
        // A folder in the project: its project
        std::fs::create_dir_all(app.join("src")).unwrap();
        assert_ne!(
            workspaces.add_folder("work", &app.join("src")).unwrap()["result"],
            json!("no_project")
        );
        assert_eq!(ids_in(&workspaces.get("work").unwrap()), vec!["app-id"]);
        // No project: said so, nothing written
        let plain = home.join("plain");
        std::fs::create_dir_all(&plain).unwrap();
        let none = workspaces.add_folder("work", &plain).unwrap();
        assert_eq!(
            none,
            json!({"result": "no_project", "folder": plain.to_string_lossy()})
        );
        assert!(!plain.join(atm_common::TASK_DIR).exists());
        assert_eq!(ids_in(&workspaces.get("work").unwrap()), vec!["app-id"]);
        // Set up there: a project named after the folder, with keys, in the workspace only
        let set = workspaces.set_up_folder("work", &plain).unwrap();
        assert_eq!(
            (&set["result"], &set["set_up"]),
            (&json!("added"), &json!(true)),
            "{set}"
        );
        let data: Value = serde_json::from_str(
            &std::fs::read_to_string(plain.join(atm_common::TASK_DIR).join("tasks.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(data["meta"]["project"], json!("plain"));
        assert!(data["meta"]["id"].as_str().is_some_and(|id| !id.is_empty()));
        assert_eq!(data["meta"]["key"], json!("PLAIN"), "{data}");
        let id = data["meta"]["id"].as_str().unwrap().to_string();
        assert!(ids_in(&workspaces.get("work").unwrap()).contains(&id));
        assert!(!ids_in(&workspaces.default_workspace()).contains(&id));
        // A folder with a project: only added, its data untouched
        let before =
            std::fs::read_to_string(app.join(atm_common::TASK_DIR).join("tasks.json")).unwrap();
        let again = workspaces.set_up_folder("work", &app).unwrap();
        assert_eq!(again["set_up"], json!(false), "{again}");
        assert_eq!(
            std::fs::read_to_string(app.join(atm_common::TASK_DIR).join("tasks.json")).unwrap(),
            before
        );
        std::fs::remove_dir_all(&home).unwrap();
    }

    /// ATM-840: what a picked folder can't be, refused before anything is written: a relative path, a file, a folder
    /// that isn't there, a symlinked task folder (I6), an unknown workspace
    #[test]
    fn a_picked_folder_that_isnt_one_or_links_its_task_folder_is_refused() {
        let home = state("refused");
        let workspaces = Workspaces::at(&home);
        workspaces.create("work").unwrap();
        let file = home.join("file.txt");
        std::fs::write(&file, "text").unwrap();
        let app = a_project(&home, "app");
        for folder in [
            PathBuf::from("relative/app"),
            file.clone(),
            home.join("gone"),
        ] {
            for result in [
                workspaces.add_folder("work", &folder),
                workspaces.set_up_folder("work", &folder),
            ] {
                assert!(
                    matches!(result, Err(Error::Invalid(_))),
                    "{folder:?}: {result:?}"
                );
            }
        }
        #[cfg(unix)]
        {
            let linked = home.join("linked");
            std::fs::create_dir_all(&linked).unwrap();
            std::os::unix::fs::symlink(
                app.join(atm_common::TASK_DIR),
                linked.join(atm_common::TASK_DIR),
            )
            .unwrap();
            for result in [
                workspaces.add_folder("work", &linked),
                workspaces.set_up_folder("work", &linked),
            ] {
                let message = format!("{result:?}");
                assert!(result.is_err() && message.contains("symlink"), "{message}");
            }
        }
        assert!(matches!(
            workspaces.add_folder("nope", &app),
            Err(Error::NotFound(_))
        ));
        assert!(matches!(
            workspaces.set_up_folder("nope", &app),
            Err(Error::NotFound(_))
        ));
        assert_eq!(
            ids_in(&workspaces.get("work").unwrap()),
            Vec::<String>::new()
        );
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_files_stamp_is_its_size_and_time_or_null_when_it_isnt_there() {
        let home = state("stamp");
        let file = home.join("f.txt");
        assert_eq!(file_stamp(&file), Value::Null);
        std::fs::write(&file, "abc").unwrap();
        let stamp = file_stamp(&file);
        assert_eq!(stamp[0], json!(3));
        assert!(stamp[1].as_str().is_some_and(|t| t.parse::<u128>().is_ok()));
        assert_eq!(
            folder(&json!({})),
            PathBuf::new(),
            "an entry without a path"
        );
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_logo_is_served_at_the_v1_address_in_default_and_the_v2_one_elsewhere() {
        let home = state("logo");
        let workspaces = Workspaces::at(&home);
        workspaces.create("work").unwrap();
        assert_eq!(workspaces.default_workspace().logo_route("p1"), "p/p1/logo");
        assert_eq!(
            workspaces.get("work").unwrap().logo_route("p1"),
            "api/v2/workspaces/work/projects/p1/logo"
        );
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_workspace_search_finds_each_projects_tasks_and_ignores_a_blank_query() {
        let home = state("search");
        let project = home.join("project");
        let tasks = project.join(atm_common::TASK_DIR).join("tasks.json");
        std::fs::create_dir_all(tasks.parent().unwrap()).unwrap();
        std::fs::write(
            &tasks,
            r#"{"meta": {"id": "one"}, "tasks": [{"id": "T-1", "name": "Parse config"}, {"id": "T-2", "name": "Other"}]}"#,
        )
        .unwrap();
        let workspaces = Workspaces::at(&home);
        let workspace = workspaces.default_workspace();
        workspace
            .add_project(Some(&project.to_string_lossy()), &home)
            .unwrap();
        assert_eq!(
            Value::Object(workspace.search("CONFIG")),
            json!({"one": ["T-1"]})
        );
        assert!(workspace.search("   ").is_empty());
        assert!(workspace.search("nothing-matches").is_empty());
        // past the query's cap, the rest doesn't count
        let long = format!("config{}", " ".repeat(SEARCH_QUERY_CAP)) + "nothing-matches";
        assert_eq!(
            Value::Object(workspace.search(&long)),
            json!({"one": ["T-1"]})
        );
        assert_eq!(
            workspaces.summary()["workspaces"],
            json!([{"id": "default", "projects": 1}])
        );
        assert!(
            matches!(workspace.member("nope"), Err(Error::NotFound(m)) if m == "unknown project")
        );
        assert!(workspace.member("one").is_ok());
        std::fs::remove_dir_all(&home).unwrap();
    }

    /// T-555: a workspace's subscription is its members' stores' and its list's, merged: a change in a member's task
    /// file and in the workspace's file are both told, and nothing once it is dropped
    #[test]
    fn a_workspace_subscription_tells_its_members_changes_and_its_lists() {
        use std::sync::mpsc::{Receiver, channel};
        use std::time::Duration;
        /// Whether nothing more is told for a second, what was told so far dropped first
        fn quiet(received: &Receiver<()>) -> bool {
            while received.try_recv().is_ok() {}
            received.recv_timeout(Duration::from_secs(1)).is_err()
        }
        let home = state("subscribe");
        let project = home.join("project");
        let tasks = project.join(atm_common::TASK_DIR).join("tasks.json");
        std::fs::create_dir_all(tasks.parent().unwrap()).unwrap();
        std::fs::write(&tasks, r#"{"meta": {"id": "one"}, "tasks": []}"#).unwrap();
        let workspaces = Workspaces::at(&home);
        let workspace = workspaces.default_workspace();
        workspace
            .add_project(Some(&project.to_string_lossy()), &home)
            .unwrap();
        let (sent, received) = channel();
        let on_change: OnChange = Arc::new(move || {
            let _ = sent.send(());
        });
        let subscription = workspace.subscribe(on_change).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        std::fs::write(
            &tasks,
            r#"{"meta": {"id": "one"}, "tasks": [{"id": "T-1"}]}"#,
        )
        .unwrap();
        received
            .recv_timeout(Duration::from_secs(10))
            .expect("told of the member's change");
        let _ = quiet(&received);
        workspace.remove_project("one", &home).unwrap();
        received
            .recv_timeout(Duration::from_secs(10))
            .expect("told of the list's change");
        drop(subscription);
        std::thread::sleep(Duration::from_millis(100));
        std::fs::write(&tasks, r#"{"meta": {"id": "one"}, "tasks": []}"#).unwrap();
        assert!(quiet(&received), "nothing once dropped");
        std::fs::remove_dir_all(&home).unwrap();
    }

    /// ATM-764: a member's documents are its working copy's, through atm-docs, and its stamp moves with them
    #[test]
    fn a_members_documents_are_its_working_copys_markdown_with_a_stamp() {
        let home = state("documents");
        let project = home.join("project");
        let folder = project.join(atm_common::TASK_DIR);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("tasks.json"),
            r#"{"meta": {"id": "one"}, "tasks": []}"#,
        )
        .unwrap();
        std::fs::write(project.join("README.md"), "# The project\n").unwrap();
        assert!(atm_db::git::git(&["init", "-q"], &project).is_some());
        let workspaces = Workspaces::at(&home);
        let workspace = workspaces.default_workspace();
        workspace
            .add_project(Some(&project.to_string_lossy()), &home)
            .unwrap();
        let member = workspace.member("one").unwrap();
        let listing = member.documents("").unwrap();
        assert_eq!(listing["documents"][0]["path"], json!("README.md"));
        assert_eq!(listing["documents"][0]["title"], json!("The project"));
        assert_eq!(listing["documents"][0]["tracked"], json!(false));
        assert!(member.documents(&"x".repeat(201)).is_err());
        let stamp = member.documents_stamp().unwrap().unwrap();
        std::fs::write(project.join("NEW.md"), "# New\n").unwrap();
        assert_ne!(member.documents_stamp().unwrap().unwrap(), stamp);
    }

    /// ATM-767: through the real watcher, a lease renewed (the claims store rewritten, only the lease moved) tells a
    /// project's subscription nothing; another holder tells it
    #[test]
    fn a_project_subscription_is_told_of_what_the_page_shows_not_a_lease_renewed() {
        use std::sync::mpsc::channel;
        use std::time::Duration;
        let home = state("subscribe-lease");
        let project = home.join("project");
        let folder = project.join(atm_common::TASK_DIR);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("tasks.json"),
            r#"{"meta": {"id": "one"}, "tasks": [{"id": "T-1", "status": "in_progress"}]}"#,
        )
        .unwrap();
        let claims = |agent: &str, until: &str| {
            std::fs::write(
                folder.join("claims-store.json"),
                json!({"claims": {"T-1": {"task": "T-1", "agent": agent,
                    "lease_expires_at": until, "renewed_at": until}}})
                .to_string(),
            )
            .unwrap();
        };
        claims("claude:a", "2026-11-24T10:00:00Z");
        let workspaces = Workspaces::at(&home);
        let workspace = workspaces.default_workspace();
        workspace
            .add_project(Some(&project.to_string_lossy()), &home)
            .unwrap();
        let member = workspace.member("one").unwrap();
        let (sent, received) = channel();
        let on_change: OnChange = Arc::new(move || {
            let _ = sent.send(());
        });
        let subscription = member.subscribe(on_change).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        claims("claude:a", "2026-11-24T10:05:00Z");
        assert!(
            received.recv_timeout(Duration::from_secs(2)).is_err(),
            "a renewal tells nothing"
        );
        claims("claude:b", "2026-11-24T10:05:00Z");
        received
            .recv_timeout(Duration::from_secs(10))
            .expect("told of the new holder");
        drop(subscription);
        std::fs::remove_dir_all(&home).unwrap();
    }
}
