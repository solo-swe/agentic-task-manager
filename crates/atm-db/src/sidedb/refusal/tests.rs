use super::*;

const REFUSED: &str = "git push: To /tmp/remote\n!\tabc:refs/x\t[remote rejected] (pre-receive hook declined)\n\
    error: failed to push some refs to '/tmp/remote'";

#[test]
fn only_a_push_the_remote_rejected_is_a_refusal() {
    for (message, kind) in [
        (REFUSED, SyncFailureKind::Refused),
        (
            "git push: ! [rejected] abc -> refs/x (fetch first)",
            SyncFailureKind::Other,
        ),
        (
            "git push: ! [rejected] abc -> refs/x (non-fast-forward)",
            SyncFailureKind::Other,
        ),
        (
            "git fetch: fatal: '/tmp/gone' does not appear to be a git repository",
            SyncFailureKind::Other,
        ),
        ("", SyncFailureKind::Other),
    ] {
        assert_eq!(failure_kind(message), kind, "{message}");
    }
}

#[test]
fn a_refusal_says_what_to_do_before_what_git_said_and_anything_else_is_left_as_it_is() {
    assert_eq!(said(REFUSED.into()), format!("{ADVICE}\n{REFUSED}"));
    assert_eq!(said("offline".into()), "offline");
}
