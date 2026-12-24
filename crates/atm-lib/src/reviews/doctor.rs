use atm_common::{ProjectRecord, ReviewState, Task, TaskHandle, TaskId, Vocabulary};

use super::{
    Kind, Project, ReviewFilter, ReviewModel, ReviewRef, ReviewStore, Status, key_of_id, kind_of,
    names_task, store, task_reference,
};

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

fn stranded(
    project: &Project,
    record: &ProjectRecord,
    reviews: &dyn ReviewStore,
    listed: &[ReviewModel],
    warned: &std::collections::HashSet<TaskId>,
) -> Vec<String> {
    let Ok(vocab) = Vocabulary::of_record(record) else {
        return Vec::new();
    };
    let undecided = |task: &Task| {
        !matches!(
            task.review_state(),
            Some(ReviewState::Approved | ReviewState::ChangesRequested | ReviewState::Rejected)
        )
    };
    let mut found = Vec::new();
    for task in record.tasks() {
        let Some(id) = task.id() else { continue };
        if task.kind(&vocab) != Some(Kind::Review) || !undecided(task) || warned.contains(id) {
            continue;
        }
        let Some(key) = task_reference(project, id.as_str()) else {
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

fn left_open(project: &Project, record: &ProjectRecord, listed: &[ReviewModel]) -> Vec<String> {
    let Ok(vocab) = Vocabulary::of_record(record) else {
        return Vec::new();
    };
    let stored = |key: &TaskHandle| {
        let id = project.resolve_task(&key.to_string()).ok()?;
        record.tasks().iter().find(|t| t.id() == Some(&id))
    };
    let mut found = Vec::new();
    for review in listed {
        let data = review.data();
        if data.status != Status::Waiting || review.covers().is_empty() {
            continue;
        }
        let outcomes: Option<Vec<String>> = review
            .covers()
            .iter()
            .map(|key| {
                let task = stored(key)?;
                let kind = task.kind(&vocab)?;
                if matches!(kind, Kind::Review | Kind::Active) {
                    return None;
                }
                let last = task.review_rounds().last()?;
                (last.to()? > data.created).then(|| last.outcome().map(|o| o.name().to_owned()))?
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
pub fn check(project: &Project, record: &ProjectRecord) -> (Vec<String>, Vec<String>) {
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
    let mut followed = std::collections::HashSet::new();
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
    warnings.extend(stranded(project, record, &store, &listed, &warned));
    warnings.extend(left_open(project, record, &listed));
    let known: std::collections::HashSet<&str> =
        listed.iter().map(|r| r.identity().id.0.as_str()).collect();
    for task in record.tasks() {
        for link in task.code_reviews() {
            let id = link.id().map_or("", |id| id.0.as_str());
            if !known.contains(id) {
                let name = link.reference().map_or(id, |r| r.0.as_str());
                warnings.push(format!(
                    "{}: its code review {name} isn't in the project (not merged here yet, or deleted)",
                    task.id().map_or("?", TaskId::as_str)
                ));
            }
        }
    }
    (errors, warnings)
}

#[cfg(test)]
mod tests;
