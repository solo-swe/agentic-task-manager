//! What is the agent's work: the tasks it held and their files, so a comment or a decision is told to the agent it is about.

use super::{
    Actor, Chain, Comment, Kind, Project, Review, ReviewHeader, ReviewStore, Status, reviews,
    watches,
};
use atm_common::TaskHandle;
use atm_review::code_review::ReviewModel;

/// What the agent works on, as atm's records have it now.
pub(super) struct Work {
    /// The task it holds now, its key.
    pub(super) held: Option<TaskHandle>,
    /// Each task it has held (started or finished), its key and the files it touched (declared, its commit's).
    pub(super) tasks: Vec<(TaskHandle, Vec<String>)>,
    /// Every other task's declared files, by key: a batch review's file another task names is that task's.
    pub(super) others: Vec<(TaskHandle, Vec<String>)>,
    /// The working copy's uncommitted files.
    pub(super) uncommitted: Vec<String>,
}

pub(super) fn declared_files(task: &atm_common::Task) -> Vec<String> {
    // Compared with git's paths, and with a review's: text, as those are
    task.files()
        .iter()
        .map(|f| f.as_str().to_string())
        .collect()
}

/// What `me` works on in `project`. The files each commit changed are kept as git said once (ATM-708), by the
/// runtime's watch store: a commit never changes, and asking git again for every task on every look made a look take
/// seconds.
pub(super) fn work_of(project: &Project, me: &Actor) -> Work {
    let mut work = Work {
        held: None,
        tasks: Vec::new(),
        others: Vec::new(),
        uncommitted: Vec::new(),
    };
    let vocab = project.store().vocabulary().ok();
    let vcs = reviews::vcs(project).ok();
    let mut known = watches(project).commit_files(project.root());
    let mut learned = false;
    for task in project.store().list_tasks().unwrap_or_default() {
        let started = task.started_by() == Some(me);
        // As a review names it: its key, never with the `~` people read (ATM-594)
        let Some(key) = reviews::handle_of(project, task) else {
            continue;
        };
        if !(started || task.completed_by() == Some(me)) {
            work.others.push((key, declared_files(task)));
            continue;
        }
        if started && vocab.is_some_and(|v| task.kind(v) == Some(Kind::Active)) {
            work.held = Some(key.clone());
        }
        let mut files = declared_files(task);
        let commit = task.commit().map(atm_common::CommitSha::as_str);
        if let Some(changed) = commit.and_then(|c| known.get(c)) {
            files.extend(changed.iter().cloned());
        } else if let (Some(vcs), Some(commit)) = (&vcs, commit)
            // The task's commit is task text: a revision only once checked (ATM-659)
            && let (Ok(parent), Ok(rev)) = (
                atm_vcs::Rev::new(&format!("{commit}^")),
                atm_vcs::Rev::new(commit),
            )
            && let Ok(diff) = vcs.diff_range(&parent, &rev, &[atm_common::TASK_DIR])
        {
            let changed: Vec<String> = diff.files.into_iter().map(|f| f.path).collect();
            files.extend(changed.iter().cloned());
            // Kept only for a commit named by its full ID: a name could move
            if atm_vcs::is_object_id(commit) {
                known.insert(commit.to_string(), changed);
                learned = true;
            }
        }
        work.tasks.push((key, files));
    }
    if learned {
        watches(project).keep_commit_files(project.root(), &known);
    }
    // Their paths only, from `git status` (ATM-982: a diff of the working copy took most of a second here, on every
    // command an agent ran once a review had changed)
    if let Some(files) = vcs.as_ref().and_then(|v| v.uncommitted_files()) {
        work.uncommitted = files.iter().map(ToString::to_string).collect();
    }
    work
}

/// Whether `path` is one of `files` (a file named, or under a folder named with a trailing `/`).
pub(super) fn touches(files: &[String], path: &str) -> bool {
    files
        .iter()
        .any(|f| f == path || (f.ends_with('/') && path.starts_with(f.as_str())))
}

/// Whether a comment is about the agent's work.
pub(super) enum Ownership {
    /// Not the agent's.
    No,
    /// The agent's, about this task, or (none) about no task of its.
    About(Option<TaskHandle>),
}

/// Whether a comment in `chain` of `review` is about the agent's `work`, and the task it is about (§3.9's table).
pub(super) fn about_my_work(
    work: &Work,
    me: &Actor,
    review: &Review,
    chain: &Chain,
    comment: &Comment,
) -> Ownership {
    use Ownership::{About, No};
    let path = chain.anchor.path.as_deref();
    let task_of_path = |path: Option<&str>| {
        path.and_then(|p| {
            work.tasks
                .iter()
                .find(|(_, files)| touches(files, p))
                .map(|(key, _)| key.clone())
        })
    };
    let mine: Vec<&TaskHandle> = work
        .tasks
        .iter()
        .map(|(key, _)| key)
        .filter(|key| review.header.tasks.contains(key))
        .collect();
    // A live review: everything in it, the task whose work touched the file, else the one held now, else none
    if review.header.status == Status::Live {
        let task = task_of_path(path).or_else(|| {
            work.held
                .clone()
                .filter(|_| path.is_none_or(|p| work.uncommitted.iter().any(|u| u == p)))
        });
        return About(task);
    }
    // Its worker answers it (ATM-1155): another's review isn't the agent's, whatever tasks it held; its own is, even
    // of a task it never started (a review it took over)
    match review.header.worker() {
        Some(worker) if worker != me => return No,
        Some(_) if mine.is_empty() => return About(review.header.tasks.first().cloned()),
        _ => {}
    }
    if mine.is_empty() {
        return No;
    }
    // A review of one of its tasks alone: everything in it
    if review.header.tasks.len() == 1 {
        return About(Some(mine[0].clone()));
    }
    // A batch review: its files, its tasks named, its own chains. A file another task it names says it touches is that
    // task's, whoever's working copy it is changed in
    if let Some(task) = task_of_path(path).filter(|t| review.header.tasks.contains(t)) {
        return About(Some(task));
    }
    let anothers = path.is_some_and(|p| {
        work.others
            .iter()
            .any(|(key, files)| review.header.tasks.contains(key) && touches(files, p))
    });
    if !anothers && path.is_some_and(|p| work.uncommitted.iter().any(|u| u == p)) {
        return About(work.held.clone());
    }
    if let Some(task) = mine
        .iter()
        .find(|key| comment.body.contains(&key.to_string()))
    {
        return About(Some((*task).clone()));
    }
    let wrote_in = chain
        .comments
        .iter()
        .any(|c| c.all().any(|x| x.author == *me));
    if wrote_in { About(None) } else { No }
}

/// A review's tasks as they are keyed now (ATM-630): a review written before a task's number moved at a merge names
/// the key it had (an alias now), an older one `~KEY` or an earlier prefix's; each resolved as every command resolves
/// one, so the agent's work is found whatever key its review was written with; an old key another task holds now as
/// the review in `store` meant it ([`reviews::key_now`]). One the project doesn't have stays. The header a watch tells
/// `review` by.
pub(super) fn keyed_now(
    project: &Project,
    store: &dyn ReviewStore,
    review: &ReviewModel,
) -> ReviewHeader {
    let mut header = atm_review::wire::header(review);
    header.tasks = reviews::covers_now(project, store, review);
    header
}

/// Whether a decided review is of the agent's work, and the task it decides: one it answers as its worker (ATM-1155);
/// with no worker, its own review, or one naming a task it has held (ATM-600).
pub(super) fn decision_about_my_work(work: &Work, me: &Actor, review: &ReviewHeader) -> Ownership {
    let task = work
        .tasks
        .iter()
        .map(|(key, _)| key)
        .find(|key| review.tasks.contains(key))
        .cloned();
    if let Some(worker) = review.worker() {
        return if worker == me {
            Ownership::About(task.or_else(|| review.tasks.first().cloned()))
        } else {
            Ownership::No
        };
    }
    let own = review.author.as_ref().is_some_and(|a| *a == *me);
    if task.is_some() || own {
        Ownership::About(task)
    } else {
        Ownership::No
    }
}
