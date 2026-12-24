use atm_common::test_dir::TestDir;
use atm_lib::FakeRepository;
use serde_json::{Value, json};

use super::super::super::test_project::{
    AGENT, DRY, JSON, TEXT, agents_commit, command, keep_review, printed, review_by_agent,
    review_folder_in_repository,
};
use super::super::ReviewCommand;
use super::super::run;
use crate::commands::{Context, WorkingFolder};

fn repository() -> FakeRepository {
    let mut repository =
        FakeRepository::with_files(&[("src/a.rs", "three\n"), ("docs/plan.md", "Plan\n")]);
    repository.commit_on_head(
        "base",
        "base",
        &[
            ("src/a.rs", Some(b"one\n".as_slice())),
            ("docs/plan.md", Some(b"Plan\n".as_slice())),
        ],
    );
    repository.commit_on_head("head", "change", &[("src/a.rs", Some(b"two\n".as_slice()))]);
    repository
}

fn tasks() -> Value {
    json!([{"id": "T-1", "name": "One", "type": "feature", "status": "in_progress", "started_by": AGENT}])
}

fn review(f: &mut WorkingFolder, words: &[&str], ctx: Context) -> atm_common::Result<String> {
    run(command::<ReviewCommand>(words), ctx, f)?;
    Ok(printed())
}

fn refusal(f: &mut WorkingFolder, words: &[&str]) -> String {
    review(f, words, TEXT).unwrap_err().to_string()
}

#[test]
fn a_review_of_a_range_is_opened_and_its_next_round_needs_one_named() {
    let dir = TestDir::new();
    let mut f = review_folder_in_repository(&dir, tasks(), &repository());
    let create = [
        "create",
        "--title",
        "The change",
        "--task",
        "T-1",
        "--range",
        "base..head",
    ];
    assert_eq!(
        review(&mut f, &create, DRY).unwrap(),
        "[dry-run] would open a review “The change” of 1 file(s)\n"
    );
    assert_eq!(
        review(&mut f, &create, TEXT).unwrap(),
        "Opened CR-1 · waiting · The change · T-1\n"
    );
    let shown = review(&mut f, &["show", "CR-1"], TEXT).unwrap();
    assert!(shown.contains("round 1 · "), "{shown}");
    assert_eq!(
        refusal(&mut f, &["round", "CR-1"]),
        "say what to review: --range BASE..HEAD or --uncommitted"
    );
    let round = review(&mut f, &["round", "CR-1", "--range", "base.."], TEXT).unwrap();
    assert!(round.starts_with("CR-1: round 2\n"), "{round}");
}

#[test]
fn a_range_is_two_commits_named_with_two_dots() {
    let dir = TestDir::new();
    let mut f = review_folder_in_repository(&dir, tasks(), &repository());
    let create = |range: &str| ["create", "--title", "x", "--range", range].map(String::from);
    let words = create("head");
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    assert_eq!(
        refusal(&mut f, &words),
        "--range takes BASE..HEAD, not head"
    );
    let words = create("nope..head");
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    assert_eq!(refusal(&mut f, &words), "nope isn't a commit here");
    assert_eq!(
        refusal(&mut f, &["create", "--title", "x"]),
        "say what to review: --range BASE..HEAD or --uncommitted"
    );
    assert_eq!(printed(), "");
}

#[test]
fn a_draft_is_reviewed_as_the_commit_adding_it_and_stays_a_draft_until_said() {
    let dir = TestDir::new();
    dir.with_file("summary.md", "What to check.\n");
    let mut f = review_folder_in_repository(&dir, tasks(), &repository());
    let create = [
        "create",
        "--title",
        "The plan",
        "--range",
        "base..head",
        "--draft",
        "--summary-file",
        "summary.md",
    ];
    let header: Value = serde_json::from_str(&review(&mut f, &create, JSON).unwrap()).unwrap();
    assert_eq!(header["status"], json!("draft"));
    let shown = review(&mut f, &["show", "CR-1"], TEXT).unwrap();
    assert!(shown.contains("What to check."), "{shown}");
}

fn noted_review(dir: &TestDir) -> WorkingFolder<'_> {
    dir.with_file("summary.md", "What the change is.\n\n");
    dir.with_file("note-2.md", "Fixed c1.\nLook at the parser.\n\n");
    dir.with_file("blank.md", "  \n\n");
    let mut f = review_folder_in_repository(dir, tasks(), &repository());
    let create = [
        "create",
        "--title",
        "The parser",
        "--range",
        "base..head",
        "--summary-file",
        "summary.md",
    ];
    review(&mut f, &create, TEXT).unwrap();
    f
}

fn noted_round(file: &str) -> [&str; 6] {
    ["round", "CR-1", "--range", "base..", "--note-file", file]
}

#[test]
fn each_round_keeps_its_own_note_and_the_summary_stays() {
    let dir = TestDir::new();
    let mut f = noted_review(&dir);
    review(&mut f, &noted_round("note-2.md"), TEXT).unwrap();
    review(&mut f, &noted_round("blank.md"), TEXT).unwrap();
    let shown: Value =
        serde_json::from_str(&review(&mut f, &["show", "CR-1"], JSON).unwrap()).unwrap();
    assert_eq!(shown["summary"], json!("What the change is.\n\n"));
    let notes: Vec<&Value> = shown["rounds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["note"])
        .collect();
    assert_eq!(
        notes,
        [
            &json!("What the change is."),
            &json!("Fixed c1.\nLook at the parser."),
            &Value::Null
        ]
    );
    let text = review(&mut f, &["show", "CR-1"], TEXT).unwrap();
    assert_eq!(text.matches("What the change is.").count(), 1, "{text}");
    assert!(
        text.contains("\n    Fixed c1.\n    Look at the parser.\n  round 3 · "),
        "{text}"
    );
}

#[test]
fn a_rounds_note_is_said_in_a_dry_run_and_one_that_cant_be_read_refuses_the_round() {
    let dir = TestDir::new();
    let mut f = noted_review(&dir);
    assert_eq!(
        review(&mut f, &noted_round("note-2.md"), DRY).unwrap(),
        "[dry-run] would add a round to CR-1, with its note\n"
    );
    let mut both = noted_round("note-2.md").to_vec();
    both.extend(["--summary-file", "summary.md"]);
    assert_eq!(
        review(&mut f, &both, DRY).unwrap(),
        "[dry-run] would add a round to CR-1, with its note and a new summary\n"
    );
    assert!(review(&mut f, &noted_round("missing.md"), TEXT).is_err());
    let after: Value =
        serde_json::from_str(&review(&mut f, &["show", "CR-1"], JSON).unwrap()).unwrap();
    assert_eq!(after["rounds"].as_array().map(Vec::len), Some(1));
}

#[test]
fn a_review_of_files_made_before_still_reads_and_its_next_round_is_named() {
    use atm_lib::reviews::{self, Patch, Status};
    let dir = TestDir::new();
    let mut f = review_folder_in_repository(&dir, tasks(), &repository());
    let added = |path: &str| {
        format!(
            "diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n@@ -0,0 +1 @@\n+x\n"
        )
    };
    let mut first = agents_commit(None);
    first.version = Box::new(reviews::DiffCodeVersion {
        base: None,
        patch: Patch(added("docs/plan.md") + &added("docs/gone.md")),
    });
    let data = review_by_agent("The plan", &[], Status::Waiting).data;
    let plan = reviews::new_code_review(data, Vec::new(), reviews::baseline_at(None));
    keep_review(&mut f, plan, &first);
    let shown = review(&mut f, &["show", "CR-1"], TEXT).unwrap();
    assert!(
        shown.contains("round 1 · files as they are · 2 file(s)"),
        "{shown}"
    );
    assert_eq!(
        refusal(&mut f, &["round", "CR-1"]),
        "say what to review: --range BASE..HEAD or --uncommitted: files as they are are no longer reviewed; commit \
         the file and name the commit"
    );
    let round = review(&mut f, &["round", "CR-1", "--range", "base..head"], TEXT).unwrap();
    assert!(round.starts_with("CR-1: round 2\n"), "{round}");
}

#[test]
fn a_live_review_is_of_the_working_copy_against_its_baseline_and_takes_no_round() {
    let dir = TestDir::new();
    let mut f = review_folder_in_repository(&dir, tasks(), &repository());
    assert_eq!(
        review(&mut f, &["live"], DRY).unwrap(),
        "[dry-run] would open a live review “Live review”\n"
    );
    assert_eq!(
        refusal(&mut f, &["live", "--base", "nope"]),
        "nope isn't a commit here"
    );
    assert_eq!(
        review(&mut f, &["live", "--base", "base"], TEXT).unwrap(),
        "Opened CR-1 · live · Live review\n"
    );
    let shown: Value =
        serde_json::from_str(&review(&mut f, &["show", "CR-1"], JSON).unwrap()).unwrap();
    assert_eq!(shown["rounds"], json!([]));
    let refused = refusal(&mut f, &["round", "CR-1", "--uncommitted"]);
    assert!(refused.contains("can't have a round"), "{refused}");
    let header: Value =
        serde_json::from_str(&review(&mut f, &["live", "--title", "Again"], JSON).unwrap())
            .unwrap();
    assert_eq!(header["status"], json!("live"));
    let (at_base, at_head) = (
        shown["header"]["baseline"].as_str(),
        header["baseline"].as_str(),
    );
    assert!(at_base.is_some_and(|b| b.len() == 40), "{shown}");
    assert!(at_head.is_some() && at_head != at_base, "{header}");
}

#[test]
fn a_live_review_named_with_a_baseline_is_compared_with_that_commit() {
    let dir = TestDir::new();
    let mut f = review_folder_in_repository(&dir, tasks(), &repository());
    let opened: Value = serde_json::from_str(&review(&mut f, &["live"], JSON).unwrap()).unwrap();
    let baseline = |f: &mut WorkingFolder| -> Value {
        let shown: Value =
            serde_json::from_str(&review(f, &["show", "CR-1"], JSON).unwrap()).unwrap();
        shown["header"]["baseline"].clone()
    };
    assert_eq!(
        review(&mut f, &["live", "CR-1", "--baseline", "base"], DRY).unwrap(),
        "[dry-run] would compare CR-1 with base\n"
    );
    assert_eq!(
        baseline(&mut f),
        opened["baseline"],
        "a dry run writes nothing"
    );
    let said = review(&mut f, &["live", "CR-1", "--baseline", "base"], TEXT).unwrap();
    assert!(
        said.starts_with("CR-1: the working copy against "),
        "{said}"
    );
    let moved = baseline(&mut f);
    assert_ne!(moved, opened["baseline"]);
    assert_eq!(
        refusal(&mut f, &["live", "CR-1", "--baseline", "nope"]),
        "nope isn't a commit here"
    );
    review(
        &mut f,
        &["create", "--title", "Commits", "--range", "base..head"],
        TEXT,
    )
    .unwrap();
    let refused = refusal(&mut f, &["live", "CR-2", "--baseline", "base"]);
    assert!(refused.contains("only a live review has one"), "{refused}");
    assert_eq!(baseline(&mut f), moved, "nothing refused is kept");
}

#[test]
fn a_live_review_is_refused_approval_and_done_says_nothing_of_it() {
    let dir = TestDir::new();
    let mut f = review_folder_in_repository(&dir, tasks(), &repository());
    review(&mut f, &["live", "--base", "base"], TEXT).unwrap();
    let person = ["submit", "CR-1", "--approve", "--agent", "Hakan Serce"];
    let refused = review(&mut f, &person, TEXT).unwrap_err();
    assert!(refused.to_string().contains("never approved"), "{refused}");
    let state = command::<crate::commands::task::TaskCommand>(&["state", "T-1", "done"]);
    let _ = crate::commands::task::run(state, TEXT, &mut f);
    let said = printed();
    assert!(!said.contains("approved in"), "{said}");
}

fn approve_cr1(f: &mut WorkingFolder) {
    review(
        f,
        &["submit", "CR-1", "--approve", "--agent", "Hakan Serce"],
        TEXT,
    )
    .unwrap();
}

#[test]
fn a_task_done_under_an_approval_that_still_counts_is_approved_in_it() {
    use atm_lib::reviews::Status;
    let dir = TestDir::new();
    let mut f = review_folder_in_repository(&dir, tasks(), &repository());
    let review = review_by_agent("x", &["T-1"], Status::Waiting);
    keep_review(&mut f, review, &agents_commit(None));
    approve_cr1(&mut f);
    let state = command::<crate::commands::task::TaskCommand>(&["state", "T-1", "done"]);
    crate::commands::task::run(state, TEXT, &mut f).unwrap();
    let said = printed();
    assert!(said.starts_with("T-1: approved in CR-1\n"), "{said}");
}

#[test]
fn an_agents_done_on_a_stale_approval_is_refused_and_an_unreadable_review_isnt_in_the_way() {
    use atm_lib::reviews::Status;
    let state = || command::<crate::commands::task::TaskCommand>(&["state", "T-1", "done"]);
    let moved_on = json!([{"id": "T-1", "name": "One", "type": "feature", "status": "in_progress",
        "started_by": AGENT, "commit": "9999999999999999999999999999999999999999"}]);
    let dir = TestDir::new();
    let mut f = review_folder_in_repository(&dir, moved_on, &repository());
    let create = [
        "create",
        "--title",
        "x",
        "--task",
        "T-1",
        "--range",
        "base..head",
    ];
    review(&mut f, &create, TEXT).unwrap();
    approve_cr1(&mut f);
    let refused = crate::commands::task::run(state(), TEXT, &mut f).unwrap_err();
    assert!(refused.to_string().contains("is stale"), "{refused}");
    let dir = TestDir::new();
    let mut f = review_folder_in_repository(&dir, tasks(), &repository());
    let review = review_by_agent("x", &["T-1"], Status::Waiting);
    keep_review(&mut f, review, &agents_commit(Some("vendor/gone")));
    approve_cr1(&mut f);
    let refused = crate::commands::task::run(state(), TEXT, &mut f).unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with("T-1 is reviewed (async): open its code review"),
        "{refused}"
    );
}

#[test]
fn uncommitted_changes_are_a_round_against_head_or_the_base_given() {
    let dir = TestDir::new();
    let mut f = review_folder_in_repository(&dir, tasks(), &repository());
    review(&mut f, &["create", "--title", "x", "--uncommitted"], TEXT).unwrap();
    assert_eq!(
        review(&mut f, &["round", "CR-1", "--uncommitted"], DRY).unwrap(),
        "[dry-run] would add a round to CR-1\n"
    );
    let round = review(
        &mut f,
        &["round", "CR-1", "--uncommitted", "--base", "base"],
        TEXT,
    )
    .unwrap();
    assert!(round.starts_with("CR-1: round 2\n"), "{round}");
}

#[test]
fn an_agents_review_of_a_task_that_cant_go_in_review_is_refused_and_nothing_written() {
    let dir = TestDir::new();
    let mut f = review_folder_in_repository(&dir, tasks(), &repository());
    let create = refusal(
        &mut f,
        &["create", "--title", "x", "--uncommitted", "--task", "T-9"],
    );
    assert!(create.contains("T-9"), "{create}");
    assert_eq!(review(&mut f, &["list"], TEXT).unwrap(), "No reviews.\n");
}

#[test]
fn reviews_are_of_changes_in_git() {
    let dir = TestDir::new();
    let mut outside = FakeRepository::default();
    outside.not_a_repository = true;
    let mut f = review_folder_in_repository(&dir, tasks(), &outside);
    assert_eq!(
        refusal(&mut f, &["create", "--title", "x", "--uncommitted"]),
        "reviews are of changes in git: this project isn't in a git repository"
    );
}
