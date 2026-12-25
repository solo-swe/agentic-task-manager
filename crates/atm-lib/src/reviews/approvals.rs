use super::{
    Error, Kind, Project, Result, ReviewFilter, ReviewRef, Status, change_task_status, key_of_id,
    kind_of, naming, rounds, store,
};
use atm_common::task::NoteText;
use atm_common::{CommitSha, ReviewState, TaskId};
use atm_review::code_review::{CodeReview, DiffCodeVersion, ReviewModel};
use atm_vcs::{Rev, Vcs};

/// The approval of a task's latest review (the newest review naming it), when that review is approved: by that review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskApproval {
    /// Nothing landed on the task since that the review didn't see: it counts.
    Current(ReviewRef),
    /// The task moved on since: for rounds of commits, a commit recorded on the task (`atm vcs commit`) after the review
    /// started that none of its rounds holds; for rounds of the working copy or of files, those files no longer what was
    /// approved. It needs a new round.
    Stale(ReviewRef),
    /// The commit recorded on the task was made before the review started, and none of its rounds holds it: the review
    /// never saw that work (ATM-1260). A round holding it, or a review of it, approves it.
    MissesTaskCommit {
        review: ReviewRef,
        commit: CommitSha,
    },
}

/// Task `id`'s approval: its latest review's, when that one is approved. None when it has no review, or its latest
/// isn't approved (waiting, sent back, closed: a later review takes an earlier approval's place).
///
/// # Errors
/// The reviews can't be read, or git fails.
pub fn approval_of(project: &Project, id: &TaskId) -> Result<Option<TaskApproval>> {
    let key = key_of_id(project, id);
    let reviews = store(project)?;
    let latest = naming(
        project,
        &*reviews,
        reviews.list(&ReviewFilter::default())?,
        Some(&key),
    )
    .into_iter()
    .next();
    let Some(latest) = latest.filter(|r| r.data().status == Status::Approved) else {
        return Ok(None);
    };
    let reference = latest.identity().reference.clone();
    let last = latest.rounds().last();
    let stored = last.and_then(|r| r.content.version.as_any().downcast_ref::<DiffCodeVersion>());
    if stored.is_some_and(|change| change.base.is_some()) {
        return Ok(None);
    }
    let (ReviewModel::Code(code), Some(_), Some(vcs)) =
        (&latest, last, project.vcs().filter(|v| v.in_repository()))
    else {
        return Ok(Some(TaskApproval::Current(reference)));
    };
    let repo = rounds::review_repository(&vcs, code)?;
    if let Some(files) = stored {
        let paths = atm_review::wire::files_of(&files.patch.0)
            .iter()
            .map(|f| atm_common::ProjectPath::parse(&f.path))
            .collect::<Result<Vec<_>>>()?;
        let now = rounds::from_files(&repo, &paths, &project.review_actor())?;
        let current = now
            .version
            .as_any()
            .downcast_ref::<DiffCodeVersion>()
            .is_some_and(|change| change.patch == files.patch);
        return Ok(Some(if current {
            TaskApproval::Current(reference)
        } else {
            TaskApproval::Stale(reference)
        }));
    }
    let recorded = project
        .store()
        .get_task(id)?
        .and_then(|t| t.commit().cloned());
    Ok(Some(match recorded {
        None => TaskApproval::Current(reference),
        Some(sha) if reviewed(&repo, code, sha.as_str()) => TaskApproval::Current(reference),
        Some(sha) if before_review(&repo, code, &sha) => TaskApproval::MissesTaskCommit {
            review: reference,
            commit: sha,
        },
        Some(_) => TaskApproval::Stale(reference),
    }))
}

fn before_review(repo: &Vcs, review: &CodeReview, sha: &CommitSha) -> bool {
    let Some(start) = review.baseline().commit().map(ToString::to_string) else {
        return false;
    };
    Rev::new(sha.as_str())
        .and_then(|commit| Ok((commit, Rev::new(&start)?)))
        .and_then(|(commit, start)| repo.is_ancestor(&commit, &start))
        .unwrap_or(false)
}

fn reviewed(repo: &Vcs, review: &CodeReview, sha: &str) -> bool {
    let same = |other: &str| other.starts_with(sha) || sha.starts_with(other);
    let holds = |base: &str, head: &str| {
        same(head)
            || Rev::new(base)
                .and_then(|b| Ok((b, Rev::new(head)?)))
                .and_then(|(b, h)| repo.commits_between(&b, &h))
                .is_ok_and(|commits| commits.iter().any(|(c, _)| same(c.as_ref())))
    };
    let mut before: Option<String> = review.baseline().commit().map(ToString::to_string);
    review.rounds().iter().any(|round| {
        let held = round.content.version.commit().is_some_and(|commit| {
            let commit = commit.to_string();
            before
                .as_deref()
                .map_or_else(|| same(&commit), |start| holds(start, &commit))
        });
        before = round
            .content
            .version
            .history_point()
            .map(ToString::to_string);
        held
    })
}

/// Before task `id` is done: its approval applied where it is. A current one, from in progress, or from to do by a
/// person (a claim given back, CMD-639), puts it in review and approves it first, its notes naming the review. A stale
/// one on a task approved in review refuses an agent's done (a person decides as they see fit). The review it was
/// approved in, when that moved the task.
///
/// # Errors
/// `Refused` for an agent's done on a stale approval; the reviews can't be read, git fails, or the task can't change
/// status.
pub fn apply_approval(project: &mut Project, id: &TaskId) -> Result<Option<ReviewRef>> {
    let Some((kind, state)) = kind_of(project, id)? else {
        return Ok(None);
    };
    let by_person = !project.review_actor().is_agent();
    match approval_of(project, id)? {
        Some(TaskApproval::Current(reference))
            if kind == Kind::Active || (kind == Kind::Todo && by_person) =>
        {
            let note = NoteText::try_from(format!("approved in {reference}"))?;
            let moves = crate::lifecycle::standing_approval(&note);
            crate::lifecycle::check_standing_approval(project, id, &moves)?;
            for change in &moves {
                change_task_status(project, change, id, None)?;
            }
            Ok(Some(reference))
        }
        Some(TaskApproval::Stale(reference))
            if kind == Kind::Review && state == Some(ReviewState::Approved) && !by_person =>
        {
            let key = key_of_id(project, id);
            Err(Error::Refused(format!(
                "{key}'s approval in {reference} is stale: a commit landed on it since. Add a round (atm review round \
                 {reference} …)"
            )))
        }
        Some(TaskApproval::MissesTaskCommit { review, commit })
            if kind == Kind::Review && state == Some(ReviewState::Approved) && !by_person =>
        {
            let key = key_of_id(project, id);
            let short = &commit.as_str()[..commit.as_str().len().min(8)];
            Err(Error::Refused(format!(
                "{key}'s commit {short} isn't in {review}: it was made before the review started, so the review never \
                 saw it. Add a round that holds it (atm review round {review} --range …), or review it on its own"
            )))
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests;
