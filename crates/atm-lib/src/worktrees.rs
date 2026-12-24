//! A project's working copies (git worktrees, for the JSON-in-git store): the
//! dashboard shows them on one board, each task from the working copy where it got furthest.

use std::collections::HashMap;

use atm_common::{Progress, Task, TaskId};
pub use atm_db::working::WorkingCopy;
use serde::{Serialize, Serializer};

use crate::project::Project;
use crate::query::{DerivedFacts, Filters, TaskView};

/// A working copy as the board lists it, served as `{path, branch, main}`, and, for each one but the main one, its
/// tasks and those the board shows from it (`tasks`, `shown`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WorktreeCopy {
    /// The working copy.
    #[serde(flatten)]
    pub copy: WorkingCopy,
    /// Its tasks that differ from the main one's; none for the main one, whose tasks are the board's own.
    #[serde(flatten)]
    pub board: Option<CopyBoard>,
}

/// What a working copy other than the main one adds to the board.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CopyBoard {
    /// Its tasks whose copy there differs from the main one's (or that only it has), each worked out there.
    pub tasks: Vec<CopyTask>,
    /// The IDs of the tasks the board shows from this copy, sorted.
    pub shown: Vec<TaskId>,
}

/// A task as a working copy has it, with what atm derives for it there: none when that copy can't be read as a
/// project of its own (served as `{}`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CopyTask {
    /// The task, as that copy's task file has it.
    pub task: Task,
    /// What atm derives for it there.
    #[serde(serialize_with = "facts_or_nothing")]
    pub derived: Option<DerivedFacts>,
}

#[allow(clippy::ref_option)] // reason: serde's serialize_with passes a reference to the field
fn facts_or_nothing<S: Serializer>(
    facts: &Option<DerivedFacts>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match facts {
        Some(facts) => facts.serialize(serializer),
        None => NoFacts {}.serialize(serializer),
    }
}

/// What a copy atm derives nothing for has instead: an empty object.
#[derive(Serialize)]
struct NoFacts {}

// Their TypeScript types, as their `Serialize` writes them
const _: () = {
    #[derive(Serialize, specta::Type)]
    #[serde(rename = "WorktreeCopy")]
    struct ServedWorktreeCopy {
        #[serde(flatten)]
        copy: WorkingCopy,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[specta(type = Vec<CopyTask>)]
        tasks: Option<Vec<CopyTask>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[specta(type = Vec<TaskId>)]
        shown: Option<Vec<TaskId>>,
    }
    impl specta::Type for WorktreeCopy {
        fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
            <ServedWorktreeCopy as specta::Type>::definition(types)
        }
    }
    /// What atm derives for a copy's task, or `{}` where the copy can't be read as a project.
    #[derive(Serialize, specta::Type)]
    #[serde(untagged, rename = "CopyFacts")]
    #[expect(dead_code, reason = "only its type is read, for TypeScript")]
    enum CopyFacts {
        Facts(Box<DerivedFacts>),
        Nothing {},
    }
    #[derive(Serialize, specta::Type)]
    #[serde(rename = "CopyTask")]
    struct ServedCopyTask {
        task: Task,
        derived: CopyFacts,
    }
    impl specta::Type for CopyTask {
        fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
            <ServedCopyTask as specta::Type>::definition(types)
        }
    }
};

/// The project's working copies, main first, as its local record lists them; none where there are none.
#[must_use]
pub fn working_copies(project: &Project) -> Vec<WorkingCopy> {
    project.local_record().working_copies()
}

/// The tasks of the working copy at `folder` as views, each worked out on that copy's own data: what `atm loop next`
/// would say there. By task ID; none when the copy can't be read.
fn copy_views(project: &Project, folder: &str) -> HashMap<TaskId, TaskView> {
    let copy = project
        .store()
        .copy_store(folder)
        .map(|store| project.on_store(store));
    // Its own tasks only: a copy's views take in no other copy's
    let views = copy.and_then(|copy| crate::query::page_of(&copy, &Filters::default(), &[]));
    views
        .into_iter()
        .flat_map(|page| page.tasks)
        .filter_map(|v| Some((v.id()?.clone(), v)))
        .collect()
}

/// A task the board shows from a linked working copy (ATM-724: its copy there got further than every other), as
/// worked out there, and the copy it comes from: its branch, else its folder.
#[derive(Debug, Clone)]
pub struct ShownCopy {
    pub view: TaskView,
    pub from: String,
}

impl ShownCopy {
    /// Its view, saying where it is from (ATM-1242: `derived.from_worktree`).
    #[must_use]
    pub fn shown(&self) -> TaskView {
        let mut view = self.view.clone();
        view.derived.from_worktree = Some(self.from.clone());
        view
    }
}

/// The tasks the board shows from linked working copies ([`worktree_copies`]' `shown`), each as worked out in its copy;
/// none without linked copies, and none from a copy that can't be read as a project.
#[must_use]
pub fn shown_copies(project: &Project) -> Vec<ShownCopy> {
    let mut shown = Vec::new();
    // Read only where there is a linked copy: a project with none reads nothing more
    if !working_copies(project).iter().any(|c| !c.main) {
        return shown;
    }
    for tree in worktree_copies(project) {
        let Some(board) = tree.board else { continue };
        let from = tree
            .copy
            .branch
            .as_ref()
            .map_or_else(|| tree.copy.path.clone(), ToString::to_string);
        for copy in board.tasks {
            let (Some(id), Some(derived)) = (copy.task.id(), copy.derived) else {
                continue;
            };
            if board.shown.contains(id) {
                shown.push(ShownCopy {
                    view: TaskView {
                        task: copy.task,
                        derived,
                    },
                    from: from.clone(),
                });
            }
        }
    }
    shown
}

/// The project's working copies, main first, and for each other one the tasks whose copy there differs from the main
/// one's (or that only it has), as views worked out in that working copy. A copy of a task decided in another working
/// copy (the coordination record's `resolved`) is left out: it is stale until `atm loop next` runs there, and would
/// otherwise outrank the decision.
///
/// Each other copy also says which of its tasks the board shows from it (ATM-724): a task's copy that got further
/// than every other, by the merge driver's ranking ([`Progress`]), the first listed on a tie (main first); a task only
/// linked copies have, from the first of them.
#[must_use]
pub fn worktree_copies(project: &Project) -> Vec<WorktreeCopy> {
    let store = project.store();
    let vocab = store.vocabulary().ok();
    let rank = |task: &Task| Progress::of(vocab.and_then(|v| task.kind(v)));
    let mut listed = copies(project);
    // The best copy of each task so far: its progress and the working copy it is from (none: main)
    let mut best: HashMap<TaskId, (Progress, Option<usize>)> = HashMap::new();
    for (at, tree) in listed.iter().enumerate() {
        let Some(board) = &tree.board else {
            for t in store.copy_tasks(&tree.copy.path) {
                if let Some(id) = t.id() {
                    best.insert(id.clone(), (rank(&t), None));
                }
            }
            continue;
        };
        for listed_task in &board.tasks {
            let Some(id) = listed_task.task.id() else {
                continue;
            };
            let here = rank(&listed_task.task);
            match best.get(id) {
                Some((there, _)) if here <= *there => {}
                _ => {
                    best.insert(id.clone(), (here, Some(at)));
                }
            }
        }
    }
    for (at, tree) in listed.iter_mut().enumerate() {
        if let Some(board) = &mut tree.board {
            board.shown = best
                .iter()
                .filter(|(_, (_, from))| *from == Some(at))
                .map(|(id, _)| id.clone())
                .collect();
            board.shown.sort();
        }
    }
    listed
}

/// The working copies with the tasks that differ in each other one, as views (`shown` still empty).
fn copies(project: &Project) -> Vec<WorktreeCopy> {
    let store = project.store();
    // A decision still to be applied where its task waits: that copy's task is stale until it is
    let local = project.local_record();
    let stale: Vec<(Option<atm_common::WorktreePath>, TaskId)> = local
        .read()
        .resolutions()
        .into_iter()
        .map(|(id, r)| (r.worktree().cloned(), id))
        .collect();
    let mut listed = Vec::new();
    let mut main: HashMap<TaskId, Task> = HashMap::new();
    for copy in local.working_copies() {
        let tasks = store.copy_tasks(&copy.path);
        if copy.main {
            for t in tasks {
                if let Some(id) = t.id() {
                    main.insert(id.clone(), t.clone());
                }
            }
            listed.push(WorktreeCopy { copy, board: None });
            continue;
        }
        let differing: Vec<Task> = tasks
            .into_iter()
            .filter(|t| {
                let id = t.id();
                id.and_then(|id| main.get(id)) != Some(t)
                    && !stale.iter().any(|(w, s)| {
                        id == Some(s) && w.as_ref().is_some_and(|w| w.as_str() == copy.path)
                    })
            })
            .collect();
        let mut views = if differing.is_empty() {
            HashMap::new()
        } else {
            copy_views(project, &copy.path)
        };
        let tasks = differing
            .into_iter()
            .map(|t| match t.id().and_then(|id| views.remove(id)) {
                Some(view) => CopyTask {
                    task: view.task,
                    derived: Some(view.derived),
                },
                None => CopyTask {
                    task: t,
                    derived: None,
                },
            })
            .collect();
        listed.push(WorktreeCopy {
            copy,
            board: Some(CopyBoard {
                tasks,
                shown: Vec::new(),
            }),
        });
    }
    listed
}

#[cfg(test)]
mod tests;
