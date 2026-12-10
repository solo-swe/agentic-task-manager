//! What the code module's tests share (ATM-918): a project on the in-memory store at a fixed time, and a repository
//! whose mock version control answers from what it holds.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use atm_common::{Error, FixedClock, Task};
use atm_db::MemoryStore;
use atm_vcs::{MockVersionControl, Vcs};
use serde_json::{Map, Value, json};

use crate::project::Project;

/// The tests' now: 2026-05-01T08:00:00Z
pub(super) const NOW: &str = "2026-05-01T08:00:00Z";

/// A commit's full object ID
pub(super) const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

/// A project with `tasks` and `archived` (JSON lists), its `meta` and `claims`, worked on by `actor` at [`NOW`].
#[allow(clippy::needless_pass_by_value)] // reason: the tests build the values inline, with json!
pub(super) fn project(
    meta: Value,
    tasks: Value,
    archived: Value,
    claims: Value,
    actor: &str,
) -> Project {
    let list = |v: &Value| -> Vec<Task> {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| Task::from_value(t.clone()))
            .collect()
    };
    let store = MemoryStore::new(
        list(&tasks),
        list(&archived),
        meta.as_object().unwrap_or(&Map::new()),
    )
    .unwrap()
    .with_claims(json!({ "claims": claims }).as_object().unwrap());
    Project::new(Box::new(store))
        .with_actor(Some(actor.into()))
        .with_clock(Arc::new(FixedClock::at_iso(NOW)))
}

/// Task `id` as the project's task file has it now.
pub(super) fn stored(project: &Project, id: &str) -> Value {
    project.store().get_task(id).unwrap().unwrap().to_value()
}

/// A commit asked of the repository: its files and its message
pub(super) type CommitRequest = (Vec<String>, String);

/// What a test's repository holds; [`FakeRepository::handle`] is a mock answering from it, which commits nothing and
/// records each commit asked of it.
#[derive(Clone, Default)]
pub(super) struct FakeRepository {
    pub(super) not_a_repository: bool,
    /// Files git knows: tracked ones, and others there
    pub(super) tracked: Vec<String>,
    pub(super) present: Vec<String>,
    /// What `changes_under` finds
    pub(super) changed: Vec<String>,
    /// Commits by name (a branch, a short SHA) to their SHA, each with its message and whether `HEAD` has it
    pub(super) commits: HashMap<String, (String, String, bool)>,
    pub(super) remote: Option<String>,
    pub(super) refuse_commit: Option<String>,
    pub(super) committed: Arc<Mutex<Vec<CommitRequest>>>,
}

impl FakeRepository {
    /// A repository holding one commit, by `name`, with `message`; `on_head` when `HEAD` has it.
    pub(super) fn with_commit(name: &str, message: &str, on_head: bool) -> Self {
        Self {
            commits: HashMap::from([(
                name.to_owned(),
                (SHA.to_owned(), message.to_owned(), on_head),
            )]),
            ..Self::default()
        }
    }

    pub(super) fn committed(&self) -> Vec<CommitRequest> {
        self.committed.lock().unwrap().clone()
    }

    pub(super) fn handle(&self) -> Vcs {
        let mut git = MockVersionControl::new();
        let held = self.clone();
        git.expect_in_repository()
            .return_const(!held.not_a_repository);
        git.expect_paths().returning(|files, _| {
            match files.iter().find(|f| f.starts_with("../")) {
                Some(outside) => Err(Error::Invalid(format!(
                    "{outside} is outside the repository"
                ))),
                None => Ok(files.to_vec()),
            }
        });
        let changed = held.changed.clone();
        git.expect_changes_under()
            .returning(move |_, _| Ok(changed.clone()));
        let tracked = held.tracked.clone();
        git.expect_tracked()
            .returning(move |relative| Some(tracked.iter().any(|t| t == relative)));
        let present = held.present.clone();
        git.expect_file_stamp().returning(move |relative| {
            present
                .iter()
                .any(|p| p == relative)
                .then_some(atm_common::FileStamp {
                    size: 1,
                    modified: 1,
                })
        });
        let (refuse, committed) = (held.refuse_commit.clone(), held.committed.clone());
        git.expect_commit().returning(move |files, message| {
            if let Some(why) = &refuse {
                return Err(Error::failed(why.clone()));
            }
            committed
                .lock()
                .unwrap()
                .push((files.to_vec(), message.to_owned()));
            Ok("c0ffee".repeat(6) + "c0ff")
        });
        let commits = held.commits.clone();
        git.expect_resolve()
            .returning(move |rev| commits.get(rev.as_str()).map(|(sha, _, _)| sha.clone()));
        let commits = held.commits.clone();
        git.expect_in_history().returning(move |sha| {
            commits
                .values()
                .any(|(s, _, on_head)| s == sha.as_str() && *on_head)
        });
        let commits = held.commits.clone();
        git.expect_message().returning(move |sha| {
            commits
                .values()
                .find(|(s, _, _)| s == sha.as_str())
                .map(|(_, message, _)| message.clone())
                .ok_or_else(|| Error::NotFound(sha.to_string()))
        });
        git.expect_remote_url().return_const(held.remote);
        Vcs::new(Arc::new(git))
    }
}
