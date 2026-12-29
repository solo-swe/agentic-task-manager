use atm_common::project::TrailerRule;
use atm_common::{ProjectPath, TASK_DIR};
use atm_vcs::Vcs;
use atm_vcs::fake::{CommitLogEntry, FakeRepository};
use serde_json::{Value, json};

use super::super::test_support::{NOW, project, stored, tid};
use super::{TaskCommit, commit_message, commit_task, folder_changes};
use crate::project::Project;

fn repository() -> FakeRepository {
    FakeRepository::with_files(&[
        (&format!("{TASK_DIR}/tasks.json"), "{}"),
        ("a", "a"),
        ("src/a.rs", "fn a() {}"),
    ])
}

fn path(text: &str) -> ProjectPath {
    ProjectPath::parse(text).unwrap()
}

fn committed(repository: &FakeRepository) -> Vec<(Vec<ProjectPath>, String)> {
    repository
        .commit_log()
        .into_iter()
        .map(|CommitLogEntry { files, message, .. }| (files, message))
        .collect()
}

fn with(meta: Value, claims: Value, actor: &str) -> Project {
    project(
        meta,
        json!([
            {"id": "T-1", "name": "Fix it", "type": "bugfix", "status": "in_progress"},
            {
                "id": "T-2", "name": "Other", "status": "in_progress", "files": ["src/shared/"],
                "description": "Like `src/mine.rs`."
            }
        ]),
        json!([{"id": "T-0", "status": "done"}]),
        claims,
        actor,
    )
}

fn plain() -> Project {
    with(json!({}), json!({}), "claude:me")
}

#[test]
fn trailers_are_removed_or_added_by_the_workflow() {
    let text = "feat: x\n\nCo-Authored-By: A <a@x>\nco-authored-by: B <b@x>\n";
    assert_eq!(commit_message(text, Some(&TrailerRule::Forbid)), "feat: x");
    let rule = TrailerRule::require(vec!["Signed-off-by: me".into()]);
    assert_eq!(
        commit_message("feat: x", Some(&rule)),
        "feat: x\n\nSigned-off-by: me"
    );
    assert_eq!(
        commit_message("feat: x\n\nSigned-off-by: me", Some(&rule)),
        "feat: x\n\nSigned-off-by: me"
    );
    assert_eq!(commit_message(text, None), text);
}

#[test]
fn a_commit_is_the_files_named_with_the_task_file_and_the_inbox_when_git_has_it() {
    let mut p = plain();
    let (inbox, archive) = (
        format!("{TASK_DIR}/inbox.json"),
        format!("{TASK_DIR}/inbox-archive.json"),
    );
    let mut vcs = repository();
    vcs.file(&inbox).tracked = true;
    vcs.file(&archive);
    let made = commit_task(
        &mut p,
        Some(&vcs.handle()),
        &tid("T-1"),
        &[path("src/a.rs")],
        None,
    )
    .unwrap();
    let (files, message) = committed(&vcs)[0].clone();
    assert_eq!(
        files,
        [
            path("src/a.rs"),
            path(&format!("{TASK_DIR}/tasks.json")),
            path(&inbox),
            path(&archive)
        ]
    );
    assert_eq!(message, "feat(T-1): Fix it");
    assert_eq!(
        json!(made).to_string(),
        json!({"task": "T-1", "commit": made.commit, "message": "feat(T-1): Fix it", "files": files})
            .to_string()
    );
    let task = stored(&p, "T-1");
    assert_eq!(task["commit"], json!(made.commit));
    assert_eq!(task["updated_at"], json!(NOW));
    assert_eq!(vcs.commit_log()[0].sha, made.commit.as_str());
    let mut p = plain();
    let bare = repository();
    commit_task(
        &mut p,
        Some(&bare.handle()),
        &tid("T-1"),
        &[path("a")],
        None,
    )
    .unwrap();
    assert_eq!(
        committed(&bare)[0].0,
        [path("a"), path(&format!("{TASK_DIR}/tasks.json"))]
    );
}

#[test]
fn a_project_whose_tasks_git_doesnt_hold_commits_only_the_files_named() {
    let mut p = plain();
    let vcs = FakeRepository::with_files(&[("a", "a")]);
    commit_task(&mut p, Some(&vcs.handle()), &tid("T-1"), &[path("a")], None).unwrap();
    assert_eq!(committed(&vcs)[0].0, [path("a")]);
}

#[test]
fn a_commit_says_its_task_short_id_and_its_messages_first_line() {
    let made = |commit: &str, message: &str| TaskCommit {
        task: tid("T-1"),
        commit: atm_common::CommitSha::parse(commit).unwrap(),
        message: message.into(),
        files: Vec::new(),
        warning: None,
    };
    assert_eq!(
        made("0123456789abcdef", "feat(T-1): Fix it\n\nWhy.").line(),
        "T-1: committed 0123456 feat(T-1): Fix it"
    );
    assert_eq!(made("abc", "x").line(), "T-1: committed abc x");
}

#[test]
fn the_task_file_named_among_the_files_goes_in_once() {
    let mut p = plain();
    let vcs = repository();
    let task_file = path(&format!("{TASK_DIR}/tasks.json"));
    commit_task(
        &mut p,
        Some(&vcs.handle()),
        &tid("T-1"),
        std::slice::from_ref(&task_file),
        None,
    )
    .unwrap();
    assert_eq!(committed(&vcs)[0].0, [task_file]);
}

#[test]
fn the_workflows_template_and_trailer_rule_make_the_message() {
    let meta = json!({"workflow": {"type": "direct", "commit_template": "{type}({id}): {name}\n\nCo-Authored-By: x", "trailers": "forbid"}});
    let mut p = with(meta, json!({}), "claude:me");
    let vcs = repository();
    commit_task(&mut p, Some(&vcs.handle()), &tid("T-1"), &[path("a")], None).unwrap();
    assert_eq!(committed(&vcs)[0].1, "bugfix(T-1): Fix it");
    commit_task(
        &mut p,
        Some(&vcs.handle()),
        &tid("T-1"),
        &[path("a")],
        Some("{name} ({uuid})"),
    )
    .unwrap();
    assert_eq!(committed(&vcs)[1].1, "Fix it (T-1)");
}

#[test]
fn with_task_keys_the_id_in_a_message_is_the_tasks_key() {
    let mut p = project(
        json!({"format": 2, "key": "ATM"}),
        json!([{"id": "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b", "number": 7, "name": "Keyed", "type": "feature", "status": "in_progress"}]),
        json!([]),
        json!({}),
        "claude:me",
    );
    let vcs = repository();
    commit_task(
        &mut p,
        Some(&vcs.handle()),
        &tid("0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b"),
        &[path("a")],
        Some("{id} {uuid}"),
    )
    .unwrap();
    assert_eq!(
        committed(&vcs)[0].1,
        "ATM-7 0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b"
    );
}

#[test]
fn a_message_whose_subject_doesnt_name_the_task_as_its_scope_is_committed_with_a_warning() {
    let keyed = || {
        project(
            json!({"format": 2, "key": "ATM"}),
            json!([{"id": "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b", "number": 7, "name": "Keyed", "type": "feature", "status": "in_progress"}]),
            json!([]),
            json!({}),
            "claude:me",
        )
    };
    for (message, warned) in [
        (Some("feat(ATM-7): the scope"), false),
        (Some("ATM-7: Add notes"), true),
        (Some("no key at all"), true),
        (Some("feat(ATM-8): another task's"), true),
        (None, false),
    ] {
        let mut p = keyed();
        let vcs = repository();
        let made = commit_task(
            &mut p,
            Some(&vcs.handle()),
            &tid("0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b"),
            &[path("a")],
            message,
        )
        .unwrap();
        assert_eq!(committed(&vcs).len(), 1, "committed: {message:?}");
        assert_eq!(made.warning.is_some(), warned, "{message:?}");
        assert_eq!(json!(made).get("warning").is_some(), warned, "--json too");
        if let Some(warning) = made.warning {
            assert!(warning.contains("`feat(ATM-7): …`"), "{warning}");
        }
    }
}

#[test]
fn a_commit_is_refused_without_git_files_a_live_task_or_a_message() {
    let vcs = repository();
    let mut outside = repository();
    outside.not_a_repository = true;
    let refused = |p: &mut Project, vcs: Option<&Vcs>, id: &str, files: &[ProjectPath], message| {
        commit_task(p, vcs, &tid(id), files, message)
            .unwrap_err()
            .to_string()
    };
    let mut p = plain();
    let a = [path("a")];
    assert_eq!(
        refused(&mut p, None, "T-1", &a, None),
        "atm vcs commit needs a git repository"
    );
    assert_eq!(
        refused(&mut p, Some(&outside.handle()), "T-1", &a, None),
        "atm vcs commit needs a git repository"
    );
    assert!(
        refused(&mut p, Some(&vcs.handle()), "T-1", &[], None)
            .starts_with("atm vcs commit needs --file")
    );
    assert!(refused(&mut p, Some(&vcs.handle()), "T-9", &a, None).contains("T-9"));
    assert!(refused(&mut p, Some(&vcs.handle()), "T-0", &a, None).contains("archived"));
    assert_eq!(
        refused(&mut p, Some(&vcs.handle()), "T-1", &a, Some("  ")),
        "the commit message is empty"
    );
    assert!(
        refused(&mut p, Some(&vcs.handle()), "T-1", &[path("nope.rs")], None)
            .contains("no such file")
    );
    assert_eq!(committed(&vcs), [], "nothing committed");
    let mut hooked = repository();
    hooked.refusing_hook = Some("the pre-commit hook said no".into());
    assert_eq!(
        refused(&mut p, Some(&hooked.handle()), "T-1", &a, None),
        "the pre-commit hook said no"
    );
    assert_eq!(stored(&p, "T-1").get("commit"), None);
}

#[test]
fn a_folder_with_a_file_another_agents_claimed_task_lists_is_refused() {
    let claims = json!({
        "T-2": {"task": "T-2", "agent": "claude:other", "lease_expires_at": "2099-01-01T00:00:00Z"},
        "T-3": {"agent": "claude:other"}
    });
    let vcs = FakeRepository::with_files(&[("src/mine.rs", "m"), ("src/shared/x.rs", "x")]);
    let changes = |p: &Project, vcs: &FakeRepository, task: &str| {
        folder_changes(
            p,
            Some(&vcs.handle()),
            &tid(task),
            &["src".into()],
            std::path::Path::new("."),
        )
    };
    let p = with(json!({}), claims.clone(), "claude:me");
    assert_eq!(
        changes(&p, &vcs, "T-1").unwrap_err().to_string(),
        "--dir would commit src/shared/x.rs, which T-2 lists (src/shared/), claimed by claude:other: name your own files with --file"
    );
    let mine = with(json!({}), claims.clone(), "claude:other");
    assert!(changes(&mine, &vcs, "T-1").is_ok());
    assert!(changes(&p, &vcs, "T-2").is_ok());
    let elsewhere = FakeRepository::with_files(&[("src/shared.rs", "s")]);
    assert_eq!(changes(&p, &elsewhere, "T-1").unwrap(), ["src/shared.rs"]);
    let mentioned = FakeRepository::with_files(&[("src/mine.rs", "m")]);
    assert_eq!(changes(&p, &mentioned, "T-1").unwrap(), ["src/mine.rs"]);
    assert_eq!(
        folder_changes(&p, None, &tid("T-1"), &[], std::path::Path::new("."))
            .unwrap_err()
            .to_string(),
        "atm vcs commit needs a git repository"
    );
}
