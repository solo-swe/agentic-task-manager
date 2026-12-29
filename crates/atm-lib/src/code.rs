mod commit;
mod commit_record;
mod pull_requests;
mod repository;

pub use commit::{TaskCommit, commit_task, folder_changes, repository_paths};
pub use commit_record::{RecordedCommit, record_commit};
pub use pull_requests::{record_merge, record_pr};
pub use repository::{default_base, ensure_repository, get_repository, set_repository};

#[cfg(test)]
mod test_support;
