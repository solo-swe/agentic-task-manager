//! The code side of tasks (the Python atm's `lib/code.py`; docs/v4/atm-cli.md §4.5, data-model.md §4): committing a
//! task's files ([`commit`]), recording a commit that exists ([`commit_record`]), the pull request that contains tasks
//! and its merge ([`pull_requests`]), and the repository's web address ([`repository`]). Commits go through the
//! project's version control ([`atm_vcs::Vcs`]); tasks.json travels with every code commit.

mod commit;
mod commit_record;
mod pull_requests;
mod repository;

pub use commit::{TaskCommit, commit_task, folder_changes, head_commit, repository_paths};
pub use commit_record::{RecordedCommit, record_commit};
pub use pull_requests::{record_merge, record_pr};
pub use repository::{default_base, ensure_repository, get_repository, set_repository};

#[cfg(test)]
mod test_support;
