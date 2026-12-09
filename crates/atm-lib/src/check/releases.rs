//! The project's releases as its sprints and tasks see them: a sprint's release must be one, and a planned release
//! whose tasks are all merged is worth a word.

use atm_common::py::{py_repr, py_str, truthy};
use atm_common::{Kind, Vocabulary};
use serde_json::{Map, Value};

/// A sprint naming a release that isn't one of `meta.releases` is an error.
pub(super) fn check_sprint_releases(vocab: &Vocabulary, errors: &mut Vec<String>) {
    for sprint in &vocab.sprints {
        if let Some(release) = sprint.get("release").filter(|r| truthy(r))
            && vocab.find_release(release).is_none()
        {
            errors.push(format!(
                "the sprint {}: the release {} is not one of meta.releases",
                py_repr(sprint.get("id").unwrap_or(&Value::Null)),
                py_repr(release)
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
        let Some(id) = release.get("id") else {
            continue;
        };
        if release
            .get("state")
            .and_then(Value::as_str)
            .unwrap_or("planned")
            != "planned"
        {
            continue;
        }
        let mine: Vec<&Map<String, Value>> = tasks
            .iter()
            .filter_map(Value::as_object)
            .filter(|t| vocab.effective_release(t).as_ref() == Some(id))
            .filter(|t| vocab.kind_of(t.get("status")) != Some(Kind::Skipped))
            .collect();
        let merged = |t: &&Map<String, Value>| t.get("merged_at").is_some_and(truthy);
        if mine.is_empty() || !mine.iter().all(merged) {
            continue;
        }
        let pr = mine
            .iter()
            .max_by_key(|t| t.get("merged_at").map(py_str))
            .and_then(|t| t.get("pr"))
            .and_then(|p| p.get("number"))
            .map(py_str);
        warnings.push(format!(
            "the release {}: all its tasks are merged, but it is still planned: atm vcs pushed --pr {} releases it",
            py_repr(id),
            pr.as_deref().unwrap_or("<n>")
        ));
    }
}

#[cfg(test)]
mod tests;
