use atm_common::quote::quoted;
use atm_common::{Kind, ReleaseState, Task, Vocabulary};

pub(super) fn check_sprint_releases(vocab: &Vocabulary, errors: &mut Vec<String>) {
    for sprint in &vocab.sprints {
        if let Some(release) = sprint.release()
            && vocab.find_release(release).is_none()
        {
            errors.push(format!(
                "the sprint {}: the release {} is not one of meta.releases",
                quoted(sprint.id().as_str()),
                quoted(release.as_str())
            ));
        }
    }
}

pub(super) fn check_merged_releases(
    vocab: &Vocabulary,
    tasks: &[Task],
    warnings: &mut Vec<String>,
) {
    for release in &vocab.releases {
        let id = release.id();
        if release.state() != ReleaseState::Planned {
            continue;
        }
        let mine: Vec<&Task> = tasks
            .iter()
            .filter(|t| vocab.effective_release(t) == Some(id))
            .filter(|t| t.kind(vocab) != Some(Kind::Skipped))
            .collect();
        if mine.is_empty() || !mine.iter().all(|t| t.is_merged()) {
            continue;
        }
        let pr = mine
            .iter()
            .max_by_key(|t| t.merged_at())
            .and_then(|t| t.pull_request_number())
            .map(|number| number.to_string());
        warnings.push(format!(
            "the release {}: all its tasks are merged, but it is still planned: atm vcs pushed --pr {} releases it",
            quoted(id.as_str()),
            pr.as_deref().unwrap_or("<n>")
        ));
    }
}

#[cfg(test)]
mod tests;
