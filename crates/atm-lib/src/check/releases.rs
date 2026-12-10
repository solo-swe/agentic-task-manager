//! The project's releases as its sprints and tasks see them: a sprint's release must be one, and a planned release
//! whose tasks are all merged is worth a word.

use atm_common::py::repr_str;
use atm_common::{Kind, ReleaseState, Task, Vocabulary};
use serde_json::Value;

/// A sprint naming a release that isn't one of `meta.releases` is an error: a release ID the project doesn't have, or
/// a text that is no release ID (the sprint reads it as none, and keeps it). One that isn't a text is the vocabulary's
/// to name.
pub(super) fn check_sprint_releases(vocab: &Vocabulary, errors: &mut Vec<String>) {
    for sprint in &vocab.sprints {
        let named = match sprint.release() {
            Some(release) => vocab
                .find_release(release.as_str())
                .is_none()
                .then(|| release.as_str().to_string()),
            None => sprint
                .malformed_fields()
                .iter()
                .find(|field| field.name() == "release")
                .and_then(|field| field.held_text().map(String::from))
                .filter(|text| !text.is_empty()),
        };
        if let Some(release) = named {
            errors.push(format!(
                "the sprint {}: the release {} is not one of meta.releases",
                repr_str(sprint.id().as_str()),
                repr_str(&release)
            ));
        }
    }
}

/// A planned release whose tasks (skipped ones aside) are all merged: recorded before T-486, when only one PR's tasks
/// counted. The warning names the `atm vcs pushed` that releases it: the PR of its last merge.
pub(super) fn check_merged_releases(
    vocab: &Vocabulary,
    tasks: &[Value],
    warnings: &mut Vec<String>,
) {
    for release in &vocab.releases {
        let id = release.id().as_str();
        if release.state() != ReleaseState::Planned {
            continue;
        }
        let mine: Vec<Task> = tasks
            .iter()
            .filter_map(|t| serde_json::from_value::<Task>(t.clone()).ok())
            .filter(|t| vocab.effective_release(t) == Some(id))
            .filter(|t| t.kind(vocab) != Some(Kind::Skipped))
            .collect();
        if mine.is_empty() || !mine.iter().all(Task::is_merged) {
            continue;
        }
        let pr = mine
            .iter()
            .max_by_key(|t| t.merged_at())
            .and_then(Task::pull_request_number)
            .map(|number| number.to_string());
        warnings.push(format!(
            "the release {}: all its tasks are merged, but it is still planned: atm vcs pushed --pr {} releases it",
            repr_str(id),
            pr.as_deref().unwrap_or("<n>")
        ));
    }
}

#[cfg(test)]
mod tests;
