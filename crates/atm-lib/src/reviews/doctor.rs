//! `atm doctor`'s checks of the reviews and the tasks they name, and what a task's move to review asks of them.

use atm_common::{ReviewState, TaskHandle, TaskId, Vocabulary};

use super::{
    Kind, Project, ReviewFilter, ReviewModel, ReviewRef, ReviewStore, Status, Value, id_of,
    key_of_id, kind_of, names_task, store, task_reference,
};

/// The states of a review a task waits on (ATM-770): waiting, live, or sent back (a draft puts no task in review)
const AWAITED: [Status; 3] = [Status::Waiting, Status::Live, Status::ChangesRequested];

/// The references of the reviews a task waits on (ATM-770): those waiting, live or sent back that name task `id` (as
/// stored), by whatever key they were written with.
///
/// # Errors
/// The reviews can't be read.
pub fn awaited_reviews(project: &Project, id: &TaskId) -> atm_common::Result<Vec<ReviewRef>> {
    let reviews = store(project)?;
    let key = key_of_id(project, id);
    Ok(reviews
        .list(&ReviewFilter::default())?
        .into_iter()
        .filter(|r| {
            AWAITED.contains(&r.data().status) && names_task(project, Some(&*reviews), r, &key)
        })
        .map(|r| r.identity().reference.clone())
        .collect())
}

/// The tasks stranded in review (ATM-770): in review, their review not decided, and no review they wait on (`listed`
/// of `reviews`), so nothing in the dashboard decides them (an agent asked for one without a code review, before atm
/// refused that). Those in `warned` are named already.
fn stranded(
    project: &Project,
    document: &Value,
    reviews: &dyn ReviewStore,
    listed: &[ReviewModel],
    warned: &std::collections::HashSet<TaskId>,
) -> Vec<String> {
    let Ok(vocab) = Vocabulary::of_stored(document) else {
        return Vec::new();
    };
    let undecided = |task: &Value| {
        !matches!(
            task.get("review_state").and_then(Value::as_str),
            Some("approved" | "changes_requested" | "rejected")
        )
    };
    let mut found = Vec::new();
    for task in document["tasks"].as_array().into_iter().flatten() {
        let Some(id) = id_of(task) else { continue };
        if vocab.kind_of(task.get("status")) != Some(Kind::Review)
            || !undecided(task)
            || TaskId::parse(id).is_ok_and(|id| warned.contains(&id))
        {
            continue;
        }
        let Some(key) = task_reference(project, id) else {
            continue;
        };
        let awaited = listed.iter().any(|r| {
            AWAITED.contains(&r.data().status) && names_task(project, Some(reviews), r, &key)
        });
        if !awaited {
            found.push(format!(
                "{key}: in review with no code review waiting on it, so the dashboard can't decide it: \
                 `atm review create --task {key} …` opens one, or `atm task review approve|request-changes|reject {key}` decides it"
            ));
        }
    }
    found
}

/// The reviews left open by a decision made outside them (ATM-967, docs/task-review-state-machine.md §6.4): waiting (a
/// live review covers no task), every task they name has left review since it opened (to do, blocked, finished), each decided on the task
/// (its `reviews` record ends after the review opened), so nothing will ever decide them. Each with the command that
/// ends it, as its tasks were decided: approved, when every one of them was approved; else closed. atm never decides
/// a review itself (I23): the warning names the person's command.
fn left_open(project: &Project, document: &Value, listed: &[ReviewModel]) -> Vec<String> {
    let Ok(vocab) = Vocabulary::of_stored(document) else {
        return Vec::new();
    };
    let tasks = document["tasks"].as_array().cloned().unwrap_or_default();
    // A task by the key a review names it with, as stored
    let stored = |key: &TaskHandle| {
        let id = project.resolve_task(&key.to_string()).ok()?;
        tasks
            .iter()
            .find(|t| id_of(t) == Some(id.as_str()))
            .cloned()
    };
    let mut found = Vec::new();
    for review in listed {
        let data = review.data();
        if data.status != Status::Waiting || review.covers().is_empty() {
            continue;
        }
        // Each task's outcome decided since the review opened; none when one hasn't been, or is still at work
        let outcomes: Option<Vec<String>> = review
            .covers()
            .iter()
            .map(|key| {
                let task = stored(key)?;
                let kind = vocab.kind_of(task.get("status"))?;
                if matches!(kind, Kind::Review | Kind::Active) {
                    return None;
                }
                let last = task.get("reviews")?.as_array()?.last()?;
                let ended = atm_common::Instant::parse(last.get("to")?.as_str()?)?;
                (ended > data.created).then(|| last.get("outcome")?.as_str().map(String::from))?
            })
            .collect();
        let Some(outcomes) = outcomes else { continue };
        let reference = &review.identity().reference;
        let command = if outcomes.iter().all(|o| o == "approved") {
            format!("`atm review submit {reference} --approve`")
        } else {
            format!("`atm review close {reference} --reason '…'`")
        };
        let keys: Vec<String> = review.covers().iter().map(ToString::to_string).collect();
        found.push(format!(
            "review {reference}: still {} though {} {} decided outside it ({}): {command} ends it",
            data.status.name(),
            keys.join(", "),
            if keys.len() == 1 { "was" } else { "were" },
            outcomes.join(", ").replace('_', " ")
        ));
    }
    found
}

/// `atm doctor`'s checks of the reviews (docs/code-review-design.md §4): errors, a review atm can't read; warnings,
/// lines of `comments.md` the comment format doesn't expect, numbers two reviews share (CR-8.1 and CR-8.2), and tasks
/// linked to reviews the project doesn't have. A project without reviews has nothing to say.
#[must_use]
pub fn check(project: &Project, document: &Value) -> (Vec<String>, Vec<String>) {
    let (mut errors, mut warnings) = (Vec::new(), Vec::new());
    let store = project.review_store();
    match store.problems() {
        Ok(problems) => {
            for problem in problems {
                if problem.contains("comments.md line ") {
                    warnings.push(format!("review {problem}"));
                } else {
                    errors.push(format!("review {problem}"));
                }
            }
        }
        Err(e) => errors.push(format!("reviews: {e}")),
    }
    let listed = store.list(&ReviewFilter::default()).unwrap_or_default();
    let mut shared: Vec<u32> = listed
        .iter()
        .map(ReviewModel::identity)
        .filter(|r| r.reference.0.contains('.'))
        .map(|r| r.number)
        .collect();
    shared.dedup();
    for number in shared {
        let refs: Vec<&str> = listed
            .iter()
            .map(ReviewModel::identity)
            .filter(|r| r.number == number)
            .map(|r| r.reference.0.as_str())
            .collect();
        warnings.push(format!(
            "reviews {} share the number {number} (made in two clones; both are kept, by those names)",
            refs.join(" and ")
        ));
    }
    // A decision that didn't reach a task still waiting on it (an atm before ATM-594 named a provisional key with its
    // `~`): the review's decision, the user's, is recorded on the task with the command named (I23: never by atm). A
    // task follows its latest review (§3.8): the reviews are listed newest first, and only a task's first counts
    let mut followed = std::collections::HashSet::new();
    // The tasks warned of here: the stranded-task warning below doesn't name them again
    let mut warned = std::collections::HashSet::new();
    for review in &listed {
        let latest: Vec<&TaskHandle> = review
            .covers()
            .iter()
            .filter(|k| followed.insert((*k).clone()))
            .collect();
        let status = review.data().status;
        let (state, command) = match status {
            Status::Approved => (ReviewState::Approved, "approve"),
            Status::ChangesRequested => (ReviewState::ChangesRequested, "request-changes"),
            _ => continue,
        };
        let reference = &review.identity().reference;
        for key in latest {
            let Ok(id) = project.resolve_task(&key.to_string()) else {
                warnings.push(format!(
                    "review {reference}: it names {key}, which isn't one of the project's tasks"
                ));
                continue;
            };
            if let Ok(Some((Kind::Review, now))) = kind_of(project, &id)
                && now != Some(state)
                && now != Some(ReviewState::Approved)
            {
                let reason = if command == "approve" {
                    String::new()
                } else {
                    " --reason '…'".to_string()
                };
                warnings.push(format!(
                    "{key}: {reference} is {} but the task still waits for its review: `atm task review {command} {key}{reason}` records the decision",
                    status.name().replace('_', " ")
                ));
                warned.insert(id);
            }
        }
    }
    warnings.extend(stranded(project, document, &store, &listed, &warned));
    warnings.extend(left_open(project, document, &listed));
    let known: std::collections::HashSet<&str> =
        listed.iter().map(|r| r.identity().id.0.as_str()).collect();
    for task in document["tasks"].as_array().into_iter().flatten() {
        for link in task
            .get("code_reviews")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let id = link.get("id").and_then(Value::as_str).unwrap_or_default();
            if !known.contains(id) {
                let name = link.get("ref").and_then(Value::as_str).unwrap_or(id);
                warnings.push(format!(
                    "{}: its code review {name} isn't in the project (not merged here yet, or deleted)",
                    id_of(task).unwrap_or("?")
                ));
            }
        }
    }
    (errors, warnings)
}

#[cfg(test)]
mod tests;
