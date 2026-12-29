use super::*;

#[test]
fn each_of_sidedbs_kinds_is_atms_own() {
    for (theirs, ours) in [
        (
            sidedb::SyncFailureKind::Unreachable,
            SyncFailureKind::Unreachable,
        ),
        (sidedb::SyncFailureKind::Refused, SyncFailureKind::Refused),
        (sidedb::SyncFailureKind::Other, SyncFailureKind::Other),
    ] {
        assert_eq!(kind_of(theirs), ours, "{theirs:?}");
    }
}

#[test]
fn a_transport_failure_is_the_kind_sidedb_gives_it() {
    let transport = sidedb::TransportError::Git {
        command: "git push".into(),
        stderr: "fatal: unable to access the remote".into(),
    };
    let kind = kind_of(transport.failure_kind());
    assert_eq!(of_error(&sidedb::Error::Transport(transport)), kind);
}

#[test]
fn a_refusal_and_an_unreachable_remote_say_so_before_what_git_said() {
    assert_eq!(
        said(SyncFailureKind::Refused, "rejected".into()),
        format!("{ADVICE}\nrejected")
    );
    assert_eq!(
        said(SyncFailureKind::Unreachable, "no route".into()),
        format!("{UNREACHABLE}\nno route")
    );
    assert_eq!(
        said(SyncFailureKind::Other, "lost a race".into()),
        "lost a race"
    );
}
