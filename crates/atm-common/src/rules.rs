//! The rules of task data that reads need (the Python atm's `common/model.py`): finding a sprint or a release, a
//! task's effective release and review mode, the dependencies it still waits for, and the loop's ordering keys. Every
//! rule acts on a status's kind, never its name.

use std::cmp::Ordering;

use serde_json::Value;

use crate::error::{Error, Result};
use crate::ids::{ForeignReference, ReleaseId};
use crate::py::repr_str;
use crate::vocabulary::{Kind, REVIEW_MODES, Vocabulary};
use crate::{Component, Release, Sprint, SprintState, Task};

/// Whether a task in review is back with its agent (SR-3.9; ATM-681: the one rule): its review's decision came back,
/// `approved` (the agent finishes it) or `changes_requested` (the agent reworks it). `rejected` is the user's, and the
/// rest still wait for the reviewer.
#[must_use]
pub fn awaits_agent(review_state: Option<&str>) -> bool {
    matches!(review_state, Some("approved" | "changes_requested"))
}

/// Whether `id` is in a list-or-text field, as Python's `in` reads it: an element of a list, part of a text.
#[must_use]
pub fn contains(field: Option<&Value>, id: &str) -> bool {
    match field {
        Some(Value::Array(items)) => items.iter().any(|r| r == id),
        Some(Value::String(text)) => text.contains(id),
        _ => false,
    }
}

impl Vocabulary {
    /// The sprint with this name (compared case-insensitively), if there is one.
    #[must_use]
    pub fn find_sprint(&self, name: &str) -> Option<&Sprint> {
        self.sprints.iter().find(|s| s.is_named(name))
    }

    /// The sprint `task` is in (its `sprint`, compared case-insensitively), if the project has it (ATM-681: the one
    /// lookup).
    #[must_use]
    pub fn sprint_of(&self, task: &Task) -> Option<&Sprint> {
        self.find_sprint(task.sprint()?)
    }

    /// The ID of the sprint `task` is in, as the project writes it, if the project has that sprint.
    #[must_use]
    pub fn sprint_id_of(&self, task: &Task) -> Option<&str> {
        self.sprint_of(task).map(|sprint| sprint.id().as_str())
    }

    /// The active sprint, if one is (ATM-681: the one lookup; the vocabulary allows one at most).
    #[must_use]
    pub fn active_sprint(&self) -> Option<&Sprint> {
        self.sprints
            .iter()
            .find(|s| s.state() == SprintState::Active)
    }

    /// The release whose ID is `id` (exactly, as stored: ATM-681's one lookup), if there is one.
    #[must_use]
    pub fn find_release(&self, id: &str) -> Option<&Release> {
        self.releases.iter().find(|r| r.id() == id)
    }

    /// `release`, when `meta.releases` has it.
    ///
    /// # Errors
    /// An error naming the releases (exit code 2) when it doesn't.
    pub fn known_release(&self, release: &str) -> Result<()> {
        if self.find_release(release).is_some() {
            return Ok(());
        }
        let ids: Vec<&str> = self.releases.iter().map(|r| r.id().as_str()).collect();
        let known = if ids.is_empty() {
            "none yet: atm release add <R>".to_string()
        } else {
            ids.join(", ")
        };
        Err(Error::Invalid(format!(
            "no release {}; the releases: {known}",
            repr_str(release)
        )))
    }

    /// A task's release: its own, else its sprint's (SR-2.6), if any.
    #[must_use]
    pub fn effective_release<'a>(&'a self, task: &'a Task) -> Option<&'a str> {
        task.release().filter(|own| !own.is_empty()).or_else(|| {
            self.sprint_of(task)
                .and_then(Sprint::release)
                .map(ReleaseId::as_str)
        })
    }

    /// The component whose ID is `id`, if the project has it.
    #[must_use]
    pub fn find_component(&self, id: &str) -> Option<&Component> {
        self.components.iter().find(|c| c.id() == id)
    }

    /// A task's review mode: its own, else its first component's that has one, else the project's (SR-2.6).
    #[must_use]
    pub fn effective_review(&self, task: &Task) -> String {
        let mode =
            |given: Option<&str>| given.filter(|m| REVIEW_MODES.contains(m)).map(String::from);
        if let Some(own) = mode(task.review_mode()) {
            return own;
        }
        task.components()
            .find_map(|id| mode(self.find_component(id).and_then(Component::review)))
            .unwrap_or_else(|| self.review.clone())
    }

    /// 0 for the most urgent priority; a missing or unknown one ranks as the default priority.
    #[must_use]
    pub fn priority_rank(&self, priority: Option<&Value>) -> usize {
        let rank = |p: &str| self.priorities.iter().position(|t| t.id == p);
        priority
            .and_then(Value::as_str)
            .and_then(rank)
            .or_else(|| rank(&self.default_priority))
            .unwrap_or(0)
    }
}

/// Another project's task as the rules read it (ADR-007 §7), found there: whether it meets a dependency on it (by
/// [`dependency_met`], on that project's tasks), and its status there (none when it has no text one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForeignDependency {
    /// Whether a dependency on it is met.
    pub met: bool,
    /// Its status there.
    pub status: Option<String>,
}

/// Whether a reference names another project's task: `<project id>:<UUID>` (ADR-007 §7).
#[must_use]
pub fn is_foreign_reference(reference: &str) -> bool {
    ForeignReference::parse(reference).is_some()
}

/// The archive's task with an ID, if it has one: how the rules read the archive (an `Fn(&str) -> Result<Option<Task>>`).
pub type ArchivedTask<'a> = dyn Fn(&str) -> Result<Option<Task>> + 'a;

/// Whether `dependency`, of `kind`, is met (ATM-667, Hakan): done; or skipped as a duplicate (`duplicate_of`) of a task
/// that is done (`duplicate_done`). Any other skipped dependency is not: skipping isn't doing. The one rule for this
/// project's tasks, its archived ones and another project's.
pub fn dependency_met(
    kind: Option<Kind>,
    dependency: &Task,
    duplicate_done: &dyn Fn(&str) -> bool,
) -> bool {
    match kind {
        Some(Kind::Done) => true,
        Some(Kind::Skipped) => dependency
            .get("duplicate_of")
            .and_then(Value::as_str)
            .filter(|d| !d.is_empty())
            .is_some_and(duplicate_done),
        _ => false,
    }
}

/// The dependencies a task still waits for: those not met ([`dependency_met`]), with their status (None for one
/// without, or one that isn't text), and unknown IDs (status "missing"). A dependency only in the archive (DM-3.1, `archived(id)` returns it)
/// is a finished task: met unless it was skipped other than as a done task's duplicate. Another project's task
/// (`<project id>:<UUID>`, ADR-007 §7) is looked up there by `foreign`, read only: met by the same rule there, or waited
/// for with its status, or missing when it can't be found (`foreign` gives none).
///
/// # Errors
/// When `archived` can't read the archive.
pub fn unfinished_dependencies(
    vocab: &Vocabulary,
    tasks: &[&Task],
    task: &Task,
    archived: &ArchivedTask,
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
) -> Result<Vec<(String, Option<String>)>> {
    let status_of = |t: &Task| t.status().map(String::from);
    let missing = || Some("missing".to_string());
    // The last task with the ID, as a dict of the statuses by ID has it
    let live = |id: &str| {
        tasks
            .iter()
            .rev()
            .find(|t| t.get("id").and_then(Value::as_str) == Some(id))
            .copied()
    };
    // A duplicate is done here, in the archive (done or skipped, it was finished as itself), or in another project
    let duplicate_done = |id: &str| match (live(id), ForeignReference::parse(id)) {
        (Some(t), _) => vocab.kind_of(t.get("status")) == Some(Kind::Done),
        (None, Some(other)) => foreign(&other).is_some_and(|found| found.met),
        (None, None) => archived(id)
            .ok()
            .flatten()
            .is_some_and(|t| vocab.kind_of(t.get("status")) != Some(Kind::Skipped)),
    };
    let mut found = Vec::new();
    for dep in task
        .get("dependencies")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        match (live(dep), ForeignReference::parse(dep)) {
            (Some(t), _) => {
                if !dependency_met(vocab.kind_of(t.get("status")), t, &duplicate_done) {
                    found.push((dep.to_string(), status_of(t)));
                }
            }
            (None, Some(other)) => match foreign(&other) {
                Some(ForeignDependency { met: true, .. }) => {}
                Some(ForeignDependency { status, .. }) => found.push((dep.to_string(), status)),
                None => found.push((dep.to_string(), missing())),
            },
            (None, None) => match archived(dep)? {
                // Archived, it is finished: done (whatever status an older vocabulary gave it), or skipped
                Some(t) => {
                    let kind = match vocab.kind_of(t.get("status")) {
                        Some(Kind::Skipped) => Some(Kind::Skipped),
                        _ => Some(Kind::Done),
                    };
                    if !dependency_met(kind, &t, &duplicate_done) {
                        found.push((dep.to_string(), status_of(&t)));
                    }
                }
                None => found.push((dep.to_string(), missing())),
            },
        }
    }
    Ok(found)
}

/// Sort `T-2` before `T-10`, as the dashboard's `localeCompare(…, { numeric: true })` does: runs of digits compare as
/// numbers, the rest case-insensitively.
#[must_use]
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let parts = |s: &str| -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = Vec::new();
        for c in s.chars() {
            let digit = c.is_ascii_digit();
            match out.last_mut() {
                Some((d, run)) if *d == digit => run.push(c),
                _ => out.push((digit, c.to_string())),
            }
        }
        out
    };
    let (pa, pb) = (parts(a), parts(b));
    for (x, y) in pa.iter().zip(pb.iter()) {
        let ordering = match (x.0, y.0) {
            (true, true) => {
                let (nx, ny) = (x.1.trim_start_matches('0'), y.1.trim_start_matches('0'));
                nx.len().cmp(&ny.len()).then_with(|| nx.cmp(ny))
            }
            // Python compares an int with a str by raising; atm's IDs never get there, so ints come first
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => x.1.to_lowercase().cmp(&y.1.to_lowercase()),
        };
        if ordering != Ordering::Equal {
            return ordering;
        }
    }
    pa.len().cmp(&pb.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn task(value: Value) -> Task {
        Task::from_value(value).expect("a task")
    }

    fn vocab(meta: Value) -> Vocabulary {
        let Value::Object(meta) = meta else {
            panic!("not settings: {meta}")
        };
        Vocabulary::of_meta(&meta).unwrap()
    }

    #[test]
    fn a_task_in_review_is_back_with_its_agent_once_approved_or_sent_back() {
        for (state, back) in [
            (Some("approved"), true),
            (Some("changes_requested"), true),
            (Some("rejected"), false),
            (Some("waiting"), false),
            (Some(""), false),
            (None, false),
        ] {
            assert_eq!(awaits_agent(state), back, "{state:?}");
        }
    }

    #[test]
    fn the_active_sprint_is_the_one_active_and_none_without() {
        let id = |v: &Vocabulary| v.active_sprint().map(|s| json!(s.id()));
        // The vocabulary refuses two active sprints, so there is at most one to find
        let one = vocab(json!({"sprints": [
            {"id": "A", "state": "closed"},
            {"id": "B", "state": "active"},
            {"id": "C", "state": "planned"}
        ]}));
        assert_eq!(id(&one), Some(json!("B")));
        let none = vocab(json!({"sprints": [{"id": "A", "state": "planned"}, {"id": "B"}]}));
        assert_eq!(id(&none), None);
        assert_eq!(id(&vocab(json!({}))), None);
    }

    #[test]
    fn a_release_is_found_by_its_exact_id() {
        let v = vocab(json!({"releases": [{"id": "1.0"}, {"id": "Beta"}]}));
        assert!(v.find_release("1.0").is_some());
        assert!(v.find_release("Beta").is_some());
        assert!(v.find_release("beta").is_none(), "not in another case");
        assert!(v.find_release("2.0").is_none());
    }

    #[test]
    fn a_sprint_is_found_by_its_name_in_any_case() {
        let v = vocab(json!({"sprints": [{"id": "Alpha", "release": "1.0"}]}));
        assert!(v.find_sprint("alpha").is_some());
        assert!(v.find_sprint("Alph").is_none());
        assert_eq!(
            v.effective_release(&task(json!({"sprint": "ALPHA"}))),
            Some("1.0")
        );
        assert_eq!(
            v.effective_release(&task(json!({"sprint": "Alpha", "release": "2.0"}))),
            Some("2.0")
        );
        assert_eq!(
            v.effective_release(&task(json!({"sprint": "Alpha", "release": ""}))),
            Some("1.0"),
            "an empty one of its own is none"
        );
        assert_eq!(v.effective_release(&task(json!({}))), None);
    }

    #[test]
    fn an_unknown_release_names_the_releases() {
        assert_eq!(
            vocab(json!({}))
                .known_release("1.0")
                .unwrap_err()
                .to_string(),
            "no release '1.0'; the releases: none yet: atm release add <R>"
        );
        let v = vocab(json!({"releases": [{"id": "1.0"}, {"id": "2.0"}]}));
        assert!(v.known_release("2.0").is_ok());
        let e = v.known_release("3.0").unwrap_err();
        assert_eq!(
            (e.to_string(), e.code()),
            ("no release '3.0'; the releases: 1.0, 2.0".into(), 2)
        );
    }

    #[test]
    fn the_review_mode_is_the_tasks_its_components_or_the_projects() {
        let v = vocab(
            json!({"review": "batch", "components": [{"id": "a"}, {"id": "b", "review": "blocker"}]}),
        );
        assert_eq!(
            v.effective_review(&task(json!({"review": "async"}))),
            "async"
        );
        assert_eq!(
            v.effective_review(&task(json!({"components": ["a", "b"]}))),
            "blocker"
        );
        assert_eq!(v.effective_review(&task(json!({"review": "x"}))), "batch");
    }

    /// No other project's task is found
    fn no_other(_: &ForeignReference) -> Option<ForeignDependency> {
        None
    }

    /// ADR-007 §7: another project's task, looked up there: met as it says, waited for with its status there, missing
    /// when it can't be found; a duplicate of it met when it is
    #[test]
    fn another_projects_dependency_is_met_as_its_project_says() {
        const DONE: &str = "b-id:0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a01";
        const WORKING: &str = "b-id:0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a02";
        const GONE: &str = "c-id:0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a03";
        let v = vocab(json!({}));
        let others = |r: &ForeignReference| match r.to_string().as_str() {
            DONE => Some(ForeignDependency {
                met: true,
                status: Some("done".into()),
            }),
            WORKING => Some(ForeignDependency {
                met: false,
                status: Some("in_progress".into()),
            }),
            _ => None,
        };
        let skipped =
            |of: &str| task(json!({"id": "S-1", "status": "skipped", "duplicate_of": of}));
        let waits = |deps: Value, live: &[&Task]| {
            let me = task(json!({"id": "ME", "dependencies": deps}));
            let mut all = live.to_vec();
            all.push(&me);
            unfinished_dependencies(&v, &all, &me, &|_| Ok(None), &others).unwrap()
        };
        assert_eq!(
            waits(json!([DONE, WORKING, GONE]), &[]),
            [
                (WORKING.to_string(), Some("in_progress".to_string())),
                (GONE.to_string(), Some("missing".to_string()))
            ]
        );
        // Skipped here as a duplicate of the other project's task: met only when that is
        assert_eq!(waits(json!(["S-1"]), &[&skipped(DONE)]), []);
        assert_eq!(
            waits(json!(["S-1"]), &[&skipped(WORKING)]),
            [("S-1".to_string(), Some("skipped".to_string()))]
        );
        assert_eq!(
            waits(json!(["S-1"]), &[&skipped(GONE)]),
            [("S-1".to_string(), Some("skipped".to_string()))]
        );
    }

    #[test]
    fn unfinished_dependencies_skip_done_and_archived_ones() {
        let v = vocab(json!({}));
        let (done, todo, odd, me) = (
            task(json!({"id": "T-1", "status": "done"})),
            task(json!({"id": "T-2", "status": "todo"})),
            // A status that isn't text (a bad merge): waited for, with none
            task(json!({"id": "T-5", "status": 5})),
            task(json!({"id": "T-4", "dependencies": ["T-1", "T-2", "T-3", "T-9", "T-5"]})),
        );
        let archived =
            |id: &str| Ok((id == "T-3").then(|| task(json!({"id": "T-3", "status": "done"}))));
        let found =
            unfinished_dependencies(&v, &[&done, &todo, &odd, &me], &me, &archived, &no_other)
                .unwrap();
        assert_eq!(
            found,
            [
                ("T-2".to_string(), Some("todo".to_string())),
                ("T-9".to_string(), Some("missing".to_string())),
                ("T-5".to_string(), None)
            ]
        );
    }

    /// ATM-667 (Hakan): a skipped dependency is met only as a duplicate of a task that is done; the same in the
    /// archive, where it was met whatever it was
    #[test]
    fn a_skipped_dependency_is_met_only_as_a_done_tasks_duplicate() {
        let v = vocab(json!({}));
        let live = [
            task(json!({"id": "T-1", "status": "done"})),
            task(json!({"id": "T-2", "status": "todo"})),
            task(json!({"id": "S-1", "status": "skipped", "duplicate_of": "T-1"})),
            task(json!({"id": "S-2", "status": "skipped", "duplicate_of": "T-2"})),
            task(json!({"id": "S-3", "status": "skipped"})),
            task(json!({"id": "S-4", "status": "skipped", "duplicate_of": "A-1"})),
            task(json!({"id": "S-5", "status": "skipped", "duplicate_of": "A-2"})),
        ];
        let archive = [
            task(json!({"id": "A-1", "status": "done"})),
            task(json!({"id": "A-2", "status": "skipped"})),
            task(json!({"id": "A-3", "status": "skipped", "duplicate_of": "T-1"})),
            task(json!({"id": "A-4", "status": "skipped"})),
            // An older vocabulary's status: archived, it was finished
            task(json!({"id": "A-5", "status": "closed"})),
        ];
        let archived = |id: &str| {
            Ok(archive
                .iter()
                .find(|t| t.get("id").and_then(Value::as_str) == Some(id))
                .cloned())
        };
        let waits = |dep: &str| {
            let me = task(json!({"id": "ME", "dependencies": [dep]}));
            let mut all: Vec<&Task> = live.iter().collect();
            all.push(&me);
            !unfinished_dependencies(&v, &all, &me, &archived, &no_other)
                .unwrap()
                .is_empty()
        };
        // Met: done; skipped as a done task's duplicate, here or archived; archived done, or of an older status
        for met in ["T-1", "S-1", "S-4", "A-1", "A-3", "A-5"] {
            assert!(!waits(met), "{met} is met");
        }
        // Not: to do; skipped as a duplicate of one not done, or of one skipped itself; skipped with no duplicate
        for open in ["T-2", "S-2", "S-3", "S-5", "A-2", "A-4"] {
            assert!(waits(open), "{open} isn't met");
        }
    }

    #[test]
    fn priorities_rank_most_urgent_first() {
        let v = vocab(json!({}));
        assert_eq!(v.priority_rank(Some(&json!("P0"))), 0);
        assert_eq!(v.priority_rank(Some(&json!("zz"))), 2);
        assert_eq!(v.priority_rank(None), 2);
    }

    #[test]
    fn ids_sort_naturally() {
        let mut ids = vec!["T-10", "T-2", "t-3", "T-1"];
        ids.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(ids, ["T-1", "T-2", "t-3", "T-10"]);
        assert_eq!(natural_cmp("T-01", "T-1"), Ordering::Equal);
    }

    #[test]
    fn contains_reads_a_list_or_a_text() {
        assert!(contains(Some(&json!(["a", "b"])), "b"));
        assert!(contains(Some(&json!("xab")), "ab"));
        assert!(!contains(Some(&json!(3)), "3"));
        assert!(!contains(None, "a"));
    }
}
