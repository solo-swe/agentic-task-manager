use atm_common::sync_status::SyncFailureKind;

const GIT_REMOTE_REJECTED: &str = "[remote rejected]";

pub(super) const ADVICE: &str = "the remote refuses to hold atm's data, so this project shares nothing through it: \
    move it to the task files, which travel on its branches, with `atm db convert --to json-git`";

pub(super) fn failure_kind(message: &str) -> SyncFailureKind {
    if message.contains(GIT_REMOTE_REJECTED) {
        SyncFailureKind::Refused
    } else {
        SyncFailureKind::Other
    }
}

pub(super) fn said(message: String) -> String {
    match failure_kind(&message) {
        SyncFailureKind::Refused => format!("{ADVICE}\n{message}"),
        SyncFailureKind::Other => message,
    }
}

#[cfg(test)]
mod tests;
