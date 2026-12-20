//! `atm vcs` on a project in memory: the PR and merge records, the repository's address, what each dry run would run,
//! and the options refused. A commit itself goes through git: atm-lib's rules on a mock repository, and the CLI suite.

use atm_common::Result;
use serde_json::{Value, json};

use super::super::test_project::{
    DRY, JSON, TEXT, command, folder, folder_in_repository, meta_now, nowhere, printed,
    stored_tasks,
};
use super::{VcsCommand, run};
use crate::commands::{Context, WorkingFolder};

const URL: &str = "https://github.com/acme/app/pull/5";

fn vcs(f: &mut WorkingFolder, words: &[&str], ctx: Context) -> Result<String> {
    run(command::<VcsCommand>(words), ctx, f)?;
    Ok(printed())
}

fn released() -> WorkingFolder<'static> {
    folder(
        json!([
            {"id": "T-1", "name": "One", "status": "done", "type": "feature", "release": "1.0"},
            {"id": "T-2", "name": "Two", "status": "done", "type": "feature", "release": "2.0"},
            {"id": "T-3", "name": "Three", "status": "todo", "type": "feature", "release": "2.0"}
        ]),
        json!([]),
        json!({"releases": [{"id": "1.0", "state": "planned"}, {"id": "2.0", "state": "planned"}]}),
    )
}

#[test]
fn a_pr_is_recorded_on_its_tasks() {
    let mut f = released();
    assert_eq!(
        vcs(
            &mut f,
            &["pr", "T-1", "T-2", "--number", "5", "--url", URL],
            TEXT
        )
        .unwrap(),
        format!("T-1, T-2: in PR #5 ({URL})\n")
    );
    assert_eq!(
        stored_tasks(f.project().unwrap())[0]["pr"]["number"],
        json!(5)
    );
    let recorded: Value = serde_json::from_str(
        &vcs(&mut f, &["pr", "T-3", "--number", "6", "--url", URL], JSON).unwrap(),
    )
    .unwrap();
    assert_eq!(
        recorded,
        json!({"tasks": ["T-3"], "pr": {"number": 6, "url": URL}})
    );
}

#[test]
fn a_pr_needs_its_number_and_url_before_anything_else() {
    for (words, refusal) in [
        (
            vec!["pr", "T-1", "--url", URL],
            "Missing option '--number'.",
        ),
        (
            vec!["pr", "T-1", "--number", "5"],
            "Missing option '--url'.",
        ),
    ] {
        assert_eq!(
            vcs(&mut nowhere(), &words, DRY).unwrap_err().to_string(),
            refusal
        );
    }
}

#[test]
fn a_merge_is_recorded_once_and_says_which_releases_it_completes() {
    let mut f = released();
    vcs(
        &mut f,
        &["pr", "T-1", "T-2", "--number", "5", "--url", URL],
        TEXT,
    )
    .unwrap();
    assert_eq!(
        vcs(
            &mut f,
            &["pushed", "--pr", "5", "--at", "2026-01-02T00:00:00Z"],
            TEXT
        )
        .unwrap(),
        "PR #5 merged: T-1, T-2\nReleased 1.0: all its tasks are merged.\n2.0 stays planned: T-3 is not merged yet.\n"
    );
    assert_eq!(
        stored_tasks(f.project().unwrap())[0]["merged_at"],
        json!("2026-01-02T00:00:00Z")
    );
    assert_eq!(
        vcs(&mut f, &["pushed", "--pr", "5"], TEXT).unwrap(),
        "PR #5: already recorded as merged\n2.0 stays planned: T-3 is not merged yet.\n"
    );
    let again: Value =
        serde_json::from_str(&vcs(&mut f, &["pushed", "--pr", "5"], JSON).unwrap()).unwrap();
    assert_eq!(again["tasks"], json!([]));
}

/// A release still waiting on more than one task says them in the plural
#[test]
fn a_release_waiting_on_several_tasks_says_them_all() {
    let mut f = folder(
        json!([
            {"id": "T-1", "status": "done", "type": "feature", "release": "2.0"},
            {"id": "T-2", "status": "todo", "type": "feature", "release": "2.0"},
            {"id": "T-3", "status": "todo", "type": "feature", "release": "2.0"}
        ]),
        json!([]),
        json!({"releases": [{"id": "2.0", "state": "planned"}]}),
    );
    vcs(&mut f, &["pr", "T-1", "--number", "5", "--url", URL], TEXT).unwrap();
    let merged = vcs(&mut f, &["pushed", "--pr", "5"], TEXT).unwrap();
    assert!(
        merged.ends_with("2.0 stays planned: T-2, T-3 are not merged yet.\n"),
        "{merged}"
    );
}

/// PR links moved from the old address are counted, in the singular or the plural
#[test]
fn the_pr_links_moved_are_counted() {
    let old =
        |n: u64| json!({"number": n, "url": format!("https://old.example/acme/app/pull/{n}")});
    let mut f = folder(
        json!([{"id": "T-1", "status": "done", "pr": old(5)}, {"id": "T-2", "status": "done", "pr": old(6)}]),
        json!([]),
        json!({}),
    );
    let set = [
        "repository",
        "https://github.com/acme/app",
        "--from",
        "https://old.example/acme/app",
    ];
    assert_eq!(
        vcs(&mut f, &set, TEXT).unwrap(),
        "Repository address set: https://github.com/acme/app (2 PR links moved from https://old.example/acme/app)\n"
    );
}

/// The merge's time is a time, refused before anything is written
#[test]
fn a_merge_time_that_isnt_one_is_refused_and_nothing_changes() {
    let mut f = released();
    vcs(&mut f, &["pr", "T-1", "--number", "5", "--url", URL], TEXT).unwrap();
    for text in ["yesterday", "", "2026-01-02"] {
        assert_eq!(
            vcs(&mut f, &["pushed", "--pr", "5", "--at", text], TEXT)
                .unwrap_err()
                .to_string(),
            format!("--at needs a time like 2026-10-24T18:00:00Z, not '{text}'"),
            "{text}"
        );
    }
    assert_eq!(stored_tasks(f.project().unwrap())[0].get("merged_at"), None);
}

#[test]
fn a_direct_push_records_nothing_and_takes_no_merge_time() {
    let mut f = released();
    assert_eq!(
        vcs(&mut f, &["pushed"], TEXT).unwrap(),
        "Nothing to record without --pr: a direct push changes no task.\n"
    );
    assert_eq!(
        serde_json::from_str::<Value>(&vcs(&mut f, &["pushed"], JSON).unwrap()).unwrap(),
        json!({"tasks": []})
    );
    assert_eq!(
        vcs(
            &mut nowhere(),
            &["pushed", "--at", "2026-01-02T00:00:00Z"],
            TEXT
        )
        .unwrap_err()
        .to_string(),
        "--at is when a PR was merged: give --pr too"
    );
}

#[test]
fn the_repository_address_is_said_set_and_moves_the_pr_links_from_the_old_one() {
    let mut f = folder(
        json!([{"id": "T-1", "status": "done", "type": "feature",
                "pr": {"number": 5, "url": "https://old.example/acme/app/pull/5"}}]),
        json!([]),
        json!({}),
    );
    assert_eq!(
        vcs(&mut f, &["repository"], TEXT).unwrap(),
        "No repository address yet. Set it with `atm vcs repository <url>` (a git remote works too).\n"
    );
    assert_eq!(
        serde_json::from_str::<Value>(&vcs(&mut f, &["repository"], JSON).unwrap()).unwrap(),
        json!({"repository": null})
    );
    assert_eq!(
        vcs(&mut f, &["repository", "https://github.com/acme/app"], TEXT).unwrap(),
        "Repository address set: https://github.com/acme/app\n"
    );
    assert_eq!(
        meta_now(&mut f)["repository"],
        json!("https://github.com/acme/app")
    );
    assert_eq!(
        vcs(&mut f, &["repository"], TEXT).unwrap(),
        "https://github.com/acme/app\n"
    );
    let moved: Value = serde_json::from_str(
        &vcs(
            &mut f,
            &[
                "repository",
                "https://github.com/acme/app",
                "--from",
                "https://old.example/acme/app",
            ],
            JSON,
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(moved["moved_links"], json!(1));
    assert_eq!(
        vcs(
            &mut f,
            &["repository", "--from", "https://old.example"],
            TEXT
        )
        .unwrap_err()
        .to_string(),
        "unexpected argument 'https://old.example' (atm vcs repository URL)"
    );
}

#[test]
fn each_dry_run_says_the_command_it_would_run() {
    for (words, would) in [
        (
            vec![
                "commit",
                "T-1",
                "--file",
                "a.rs",
                "--dir",
                "src",
                "--message",
                "m",
                "--agent",
                "codex:b",
            ],
            "atm vcs commit T-1 --file a.rs --dir src --message m --agent codex:b",
        ),
        (
            vec!["commit", "T-1", "--record", "abc"],
            "atm vcs commit T-1 --record abc",
        ),
        (
            vec![
                "pr", "T-1", "T-2", "--number", "5", "--url", URL, "--agent", "codex:b",
            ],
            "atm vcs pr T-1 T-2 --number 5 --url https://github.com/acme/app/pull/5 --agent codex:b",
        ),
        (vec!["pushed"], "atm vcs pushed"),
        (
            vec!["pushed", "--pr", "5", "--at", "2026-01-02T00:00:00Z"],
            "atm vcs pushed --pr 5 --at 2026-01-02T00:00:00Z",
        ),
        (
            vec!["repository", "https://x", "--from", "https://y"],
            "atm vcs repository https://x --from https://y",
        ),
        (vec!["rewritten", "amend"], "atm vcs rewritten amend"),
    ] {
        assert_eq!(
            vcs(&mut nowhere(), &words, DRY).unwrap(),
            format!("[dry-run] would run: {would}\n"),
            "{words:?}"
        );
    }
}

/// A repository with the task file, `a` and `src/a.rs` tracked, `src/b.rs` new
fn repository() -> atm_lib::FakeRepository {
    let mut repository = atm_lib::FakeRepository::with_files(&[
        (".agentic-task-manager/tasks.json", "{}"),
        ("a", "a"),
        ("src/a.rs", "fn a() {}"),
    ]);
    repository.file("src/b.rs").data = b"fn b() {}".to_vec();
    repository
}

fn working() -> Value {
    json!([{"id": "T-1", "name": "Fix it", "type": "bugfix", "status": "in_progress"}])
}

/// A commit is the files named and those changed under the folders named (each once), with the task file: said with
/// its files, as JSON the commit made
#[test]
fn a_commit_is_the_files_and_folders_named_and_said_with_its_files() {
    let repository = repository();
    let mut f = folder_in_repository(working(), &repository);
    let out = vcs(
        &mut f,
        &[
            "commit", "T-1", "--file", "a", "--file", "src/b.rs", "--dir", "src",
        ],
        TEXT,
    )
    .unwrap();
    let log = repository.commit_log();
    assert_eq!(log.len(), 1);
    let files: Vec<&str> = log[0]
        .files
        .iter()
        .map(atm_common::ProjectPath::as_str)
        .collect();
    assert!(
        files.contains(&"a") && files.contains(&"src/b.rs"),
        "{files:?}"
    );
    assert_eq!(
        files.iter().filter(|f| **f == "src/b.rs").count(),
        1,
        "once"
    );
    let (said, listed) = out.trim_end().split_once("\n  ").unwrap();
    assert!(said.starts_with("T-1: committed "), "{out}");
    assert_eq!(listed, files.join(", "));
    let mut again = folder_in_repository(working(), &repository);
    let made: Value =
        serde_json::from_str(&vcs(&mut again, &["commit", "T-1", "--file", "a"], JSON).unwrap())
            .unwrap();
    assert!(made["files"].is_array(), "{made}");
}

/// An existing commit recorded on the task: said, or as JSON
#[test]
fn an_existing_commit_is_recorded_on_its_task() {
    let repository = repository();
    let mut f = folder_in_repository(working(), &repository);
    vcs(&mut f, &["commit", "T-1", "--file", "a"], TEXT).unwrap();
    let sha = repository.commit_log()[0].sha.to_string();
    let out = vcs(&mut f, &["commit", "T-1", "--record", &sha], TEXT).unwrap();
    assert!(out.contains(&sha[..7]), "{out}");
    let recorded: Value =
        serde_json::from_str(&vcs(&mut f, &["commit", "T-1", "--record", &sha], JSON).unwrap())
            .unwrap();
    assert!(recorded.is_object(), "{recorded}");
}

/// ATM-1131: the rewrite hook's pairs, on standard input, recorded once and said; nothing on it, nothing recorded; a
/// line that isn't two commit IDs refused
#[test]
fn a_rewrite_the_hook_reports_is_recorded_once_and_said() {
    let mut repository = repository();
    let old = repository.commit_on_head("o1", "feat(T-1): one", &[("a", Some(b"one\n"))]);
    let new = repository.commit_on_head("n1", "feat(T-1): one", &[("a", Some(b"one!\n"))]);
    let pairs = format!("{old} {new}\n");
    let mut f = folder_in_repository(working(), &repository).given_input(&pairs);
    assert_eq!(
        vcs(&mut f, &["rewritten", "rebase"], TEXT).unwrap(),
        format!("Recorded rewrite {old}-{new}: 1 commit, 0 comments moved.\n")
    );
    // The same input again, in the same project
    assert_eq!(
        vcs(&mut f, &["rewritten", "rebase"], TEXT).unwrap(),
        format!("Rewrite {old}-{new} already recorded.\n")
    );
    let said: Value =
        serde_json::from_str(&vcs(&mut f, &["rewritten", "amend"], JSON).unwrap()).unwrap();
    assert_eq!(said["recording"], "already_recorded", "{said}");
    let mut empty = folder_in_repository(working(), &repository).given_input("");
    assert_eq!(
        vcs(&mut empty, &["rewritten", "amend"], TEXT).unwrap(),
        "Nothing rewritten: the hook named no commit.\n"
    );
    let mut bad = folder_in_repository(working(), &repository).given_input("HEAD main\n");
    assert!(vcs(&mut bad, &["rewritten", "amend"], TEXT).is_err());
}

#[test]
fn a_commit_without_version_control_or_recording_with_files_is_refused() {
    let mut f = released();
    assert_eq!(
        vcs(
            &mut f,
            &["commit", "T-1", "--record", "abc", "--file", "a.rs"],
            TEXT
        )
        .unwrap_err()
        .to_string(),
        "--record records an existing commit: no --file, --dir or --message"
    );
    assert!(vcs(&mut f, &["commit", "T-1", "--file", "a.rs"], TEXT).is_err());
    assert!(vcs(&mut f, &["commit", "T-9", "--file", "a.rs"], TEXT).is_err());
    assert_eq!(printed(), "");
}
