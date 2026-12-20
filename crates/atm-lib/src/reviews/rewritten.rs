//! A rewrite found as a round is added (ADR-018 §4.6, C10, ATM-1131): the round before ended at a commit that is no
//! longer an ancestor of the new round's, so history was rewritten between them (a rebase, an amend, a squash). The
//! old commits are paired with the new ones by [`code_review::rewrite_map`], from the review's baseline, the commit
//! both still share, so the chains on the old commits move to the new ones before the round is kept.

use atm_common::{ObjectId, Result};
use atm_review::code_review::{self, CommitId, CommitOwners, CommitSpan, Rewrite};
use atm_vcs::VersionControl;

use super::Review;

/// The rewrite between `review`'s last round and a new round ending at `new_head` in the project's repository (`vcs`),
/// when there is one: none when either round ends at no commit, the last round's commits are a submodule's (its own
/// history, not the project's), the review has no baseline, the last round's commit is an ancestor of the new one (no
/// rewrite: the branch went on), or it is the same commit.
///
/// # Errors
/// Version control's, when it can't say whether one commit is the other's ancestor or can't pair the two ranges.
pub fn rewrite_before_round(
    review: &Review,
    new_head: &ObjectId,
    vcs: &dyn VersionControl,
    owners: &CommitOwners,
) -> Result<Option<Rewrite>> {
    let last = review.rounds.iter().max_by_key(|r| r.number);
    let Some(old_head) = last
        .filter(|r| r.submodule.is_none())
        .and_then(|r| r.kind.end_commit())
        .and_then(|c| ObjectId::parse(c).ok())
    else {
        return Ok(None);
    };
    let Some(baseline) = review.header.baseline.clone() else {
        return Ok(None);
    };
    let (old_head, new_head) = (CommitId::new(old_head), CommitId::new(new_head.clone()));
    if old_head == new_head || vcs.is_ancestor(&old_head.rev(), &new_head.rev())? {
        return Ok(None);
    }
    let baseline = CommitId::new(baseline);
    let old = CommitSpan {
        base: baseline.clone(),
        head: old_head,
    };
    let new = CommitSpan {
        base: baseline,
        head: new_head,
    };
    code_review::rewrite_map(&old, &new, vcs, owners).map(Some)
}

/// What `atm vcs rewritten` recorded: the rewrite's name, its pairs, and what recording it did.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct HookRewrite {
    pub rewrite: code_review::RewriteId,
    pub pairs: usize,
    #[serde(flatten)]
    pub applied: super::RewriteApplication,
}

/// The pairs the VCS's rewrite hook reports on its input (git's `post-rewrite`: a line per rewritten commit,
/// `<old> <new>`, then anything git adds after a space, left out); blank lines skipped.
///
/// # Errors
/// A line that isn't two full commit IDs, refused whole: a hook's input atm can't read is never half recorded.
pub fn hook_pairs(input: &str) -> Result<Vec<code_review::RewrittenCommit>> {
    input
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            let mut ids = line.split_whitespace().map(ObjectId::parse);
            match (ids.next(), ids.next()) {
                (Some(Ok(old)), Some(Ok(new))) => Ok(code_review::RewrittenCommit {
                    old: CommitId::new(old),
                    new: CommitId::new(new),
                }),
                _ => Err(atm_common::Error::Invalid(format!(
                    "the rewrite hook's line isn't two full commit IDs: {}",
                    atm_common::quote::quoted(line)
                ))),
            }
        })
        .collect()
}

/// Record the rewrite the VCS's hook reported (`edit`, its pairs on `input`) beside the project's reviews and apply it
/// (ADR-018 §4.6): the chains on its old commits move to the new ones. None when the hook named no commit.
///
/// # Errors
/// The input isn't the hook's ([`hook_pairs`]), the project has no version control, or the reviews can't be written.
pub fn record_hook_rewrite(
    project: &crate::project::Project,
    edit: code_review::HistoryEdit,
    input: &str,
) -> Result<Option<HookRewrite>> {
    let pairs = hook_pairs(input)?;
    if pairs.is_empty() {
        return Ok(None);
    }
    let vcs = project.vcs().ok_or_else(|| {
        atm_common::Error::Invalid("this project has no version control to rewrite".into())
    })?;
    let rewrite = Rewrite::from_hook(edit, &pairs, &*vcs)?;
    let applied = super::record_rewrite(&mut *super::store(project)?, &rewrite)?;
    Ok(Some(HookRewrite {
        rewrite: rewrite.id(),
        pairs: rewrite.pairs.len(),
        applied,
    }))
}

#[cfg(test)]
mod tests;
