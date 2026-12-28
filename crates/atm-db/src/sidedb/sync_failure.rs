use atm_common::sync_status::SyncFailureKind;

pub(super) const ADVICE: &str = "the remote refuses to hold atm's data, so this project shares nothing through it: \
    move it to the task files, which travel on its branches, with `atm db convert --to json-git`";

pub(super) const UNREACHABLE: &str = "the remote can't be reached (offline): the changes made here are kept for the next sync that reaches it";

pub(super) fn kind_of(kind: sidedb::SyncFailureKind) -> SyncFailureKind {
    match kind {
        sidedb::SyncFailureKind::Unreachable => SyncFailureKind::Unreachable,
        sidedb::SyncFailureKind::Refused => SyncFailureKind::Refused,
        _ => SyncFailureKind::Other,
    }
}

pub(super) fn of_error(error: &sidedb::Error) -> SyncFailureKind {
    match error {
        sidedb::Error::Transport(transport) => kind_of(transport.failure_kind()),
        _ => SyncFailureKind::Other,
    }
}

pub(super) fn said(kind: SyncFailureKind, message: String) -> String {
    match kind {
        SyncFailureKind::Refused => format!("{ADVICE}\n{message}"),
        SyncFailureKind::Unreachable => format!("{UNREACHABLE}\n{message}"),
        SyncFailureKind::Other => message,
    }
}

#[cfg(test)]
mod tests;
