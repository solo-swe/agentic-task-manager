use super::{
    Actor, Chain, Comment, Kind, Project, ReviewModel, ReviewStore, Status, reviews, watches,
};
use atm_common::{ProjectPath, TaskHandle};

pub(super) struct Work {
    pub(super) held: Option<TaskHandle>,
    pub(super) tasks: Vec<(TaskHandle, Vec<String>)>,
    pub(super) others: Vec<(TaskHandle, Vec<String>)>,
    pub(super) uncommitted: Vec<String>,
}

pub(super) fn declared_files(task: &atm_common::Task) -> Vec<String> {
    task.files()
        .iter()
        .map(|f| f.as_str().to_string())
        .collect()
}

pub(super) fn work_of(project: &Project, me: &Actor) -> Work {
    let mut work = Work {
        held: None,
        tasks: Vec::new(),
        others: Vec::new(),
        uncommitted: Vec::new(),
    };
    let data = project.data();
    let vocab = data.vocabulary().ok();
    let vocab = vocab.as_ref();
    let vcs = reviews::vcs(project).ok();
    let mut known = watches(project).commit_files(project.root());
    let mut learned = false;
    for task in &data.tasks(&atm_db::Query::new()).unwrap_or_default() {
        let started = task.started_by() == Some(me);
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
            && let (Ok(parent), Ok(rev)) = (
                atm_vcs::Rev::new(&format!("{commit}^")),
                atm_vcs::Rev::new(commit),
            )
            && let Ok(diff) = vcs.diff_range(&parent, &rev, &[atm_common::TASK_DIR])
        {
            let changed: Vec<String> = diff.files.into_iter().map(|f| f.path).collect();
            files.extend(changed.iter().cloned());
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
    if let Some(files) = vcs.as_ref().and_then(|v| v.uncommitted_files()) {
        work.uncommitted = files.iter().map(ToString::to_string).collect();
    }
    work
}

pub(super) fn touches(files: &[String], path: &str) -> bool {
    files
        .iter()
        .any(|f| f == path || (f.ends_with('/') && path.starts_with(f.as_str())))
}

pub(super) fn comment_for_me(
    work: &Work,
    me: &Actor,
    review: &ReviewModel,
    chain: &Chain,
    comment: &Comment,
) -> Ownership {
    let author = &comment.content.author;
    if author == me || review.data().status.ended() {
        return Ownership::Never;
    }
    let about = about_my_work(work, me, review, chain, comment);
    if !author.is_agent() {
        return about;
    }
    let data = review.data();
    if !(data.answerable() && data.answered_by() == Some(me)) {
        return Ownership::No;
    }
    match about {
        Ownership::About(task) => Ownership::About(task),
        Ownership::No | Ownership::Never => Ownership::About(None),
    }
}

pub(super) enum Ownership {
    No,
    Never,
    About(Option<TaskHandle>),
}

pub(super) fn about_my_work(
    work: &Work,
    me: &Actor,
    review: &ReviewModel,
    chain: &Chain,
    comment: &Comment,
) -> Ownership {
    use Ownership::{About, No};
    let covers = review.covers();
    let path = chain.place.anchor.path().map(ProjectPath::as_str);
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
        .filter(|key| covers.contains(key))
        .collect();
    if review.data().status == Status::Live {
        let task = task_of_path(path).or_else(|| {
            work.held
                .clone()
                .filter(|_| path.is_none_or(|p| work.uncommitted.iter().any(|u| u == p)))
        });
        return About(task);
    }
    match review.data().worker.as_ref().map(|take| &take.by) {
        Some(worker) if worker != me => return No,
        Some(_) if mine.is_empty() => return About(covers.first().cloned()),
        _ => {}
    }
    if mine.is_empty() {
        return No;
    }
    if covers.len() == 1 {
        return About(Some(mine[0].clone()));
    }
    if let Some(task) = task_of_path(path).filter(|t| covers.contains(t)) {
        return About(Some(task));
    }
    let anothers = path.is_some_and(|p| {
        work.others
            .iter()
            .any(|(key, files)| covers.contains(key) && touches(files, p))
    });
    if !anothers && path.is_some_and(|p| work.uncommitted.iter().any(|u| u == p)) {
        return About(work.held.clone());
    }
    if let Some(task) = mine
        .iter()
        .find(|key| comment.content.body.as_str().contains(&key.to_string()))
    {
        return About(Some((*task).clone()));
    }
    let wrote_in = chain
        .published()
        .iter()
        .any(|(c, _)| c.content.author == *me);
    if wrote_in { About(None) } else { No }
}

pub(super) fn keyed_now(
    project: &Project,
    store: &dyn ReviewStore,
    review: &ReviewModel,
) -> ReviewModel {
    let mut keyed = review.clone();
    if let ReviewModel::Code(code) = &mut keyed {
        code.covers = reviews::covers_now(project, store, review);
    }
    keyed
}

pub(super) fn decision_about_my_work(work: &Work, me: &Actor, review: &ReviewModel) -> Ownership {
    let covers = review.covers();
    let task = work
        .tasks
        .iter()
        .map(|(key, _)| key)
        .find(|key| covers.contains(key))
        .cloned();
    if let Some(take) = &review.data().worker {
        return if take.by == *me {
            Ownership::About(task.or_else(|| covers.first().cloned()))
        } else {
            Ownership::No
        };
    }
    let own = review.data().author.as_ref().is_some_and(|a| *a == *me);
    if task.is_some() || own {
        Ownership::About(task)
    } else {
        Ownership::No
    }
}
