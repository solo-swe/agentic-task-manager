use std::collections::HashMap;

use atm_common::ObjectId;

use super::{RepositoryCommit, patch};
use crate::range_comparison::{PatchIdentity, RangeCommit};

pub(super) fn range_commit(
    commits: &HashMap<ObjectId, RepositoryCommit>,
    sha: &ObjectId,
) -> RangeCommit {
    let commit = &commits[sha];
    let none = patch::Files::new();
    let before = commit
        .parent
        .as_ref()
        .and_then(|parent| commits.get(parent))
        .map_or(&none, |parent| &parent.files);
    let paths: std::collections::BTreeSet<&String> =
        before.keys().chain(commit.files.keys()).collect();
    let changed: Vec<String> = paths
        .into_iter()
        .filter(|path| before.get(*path) != commit.files.get(*path))
        .map(|path| {
            let empty = Vec::new();
            let old = before.get(path).unwrap_or(&empty);
            let new = commit.files.get(path).unwrap_or(&empty);
            format!("{path}\n{}", hunks(old, new))
        })
        .collect();
    RangeCommit {
        sha: sha.clone(),
        message: commit.message.trim().to_owned(),
        identity: (!changed.is_empty()).then(|| PatchIdentity(changed.join("\n"))),
    }
}

fn hunks(old: &[u8], new: &[u8]) -> String {
    let (Some(old), Some(new)) = (patch::lines(old), patch::lines(new)) else {
        return format!("binary {old:?} {new:?}");
    };
    patch::alignment(&old, &new)
        .into_iter()
        .map(|(gone, put)| {
            let before = &old[gone.start.saturating_sub(CONTEXT)..gone.start];
            let after = &old[gone.end..(gone.end + CONTEXT).min(old.len())];
            before
                .iter()
                .map(|l| format!(" {l}"))
                .chain(old[gone].iter().map(|l| format!("-{l}")))
                .chain(new[put].iter().map(|l| format!("+{l}")))
                .chain(after.iter().map(|l| format!(" {l}")))
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("@@\n")
}

const CONTEXT: usize = 3;

#[cfg(test)]
mod tests;
