//! Opening a review and its rounds on a project whose version control is a fake repository (its commits `base` and
//! `head`, its working copy changed since) and whose reviews are kept in memory: what each kind of round is made of,
//! what each command says, as text and as JSON, and what it refuses.

use atm_common::test_dir::TestDir;
use atm_lib::FakeRepository;
use serde_json::{Value, json};

use super::super::super::test_project::{
    AGENT, DRY, JSON, TEXT, command, printed, review_folder_in_repository,
};
use super::super::ReviewCommand;
use super::super::run;
use crate::commands::{Context, WorkingFolder};

/// `src/a.rs` one line at `base`, another at `head` (`HEAD`), a third in the working copy; `docs/plan.md` as it was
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
    // A range without its end is to HEAD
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

/// CR-1, of the range `base..head`, opened with the summary "What the change is."; beside it the note files `note-2.md`
/// and `blank.md` (one that says nothing)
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

/// The words of a round of CR-1 from `base..`, with the note in `file`
fn noted_round(file: &str) -> [&str; 6] {
    ["round", "CR-1", "--range", "base..", "--note-file", file]
}

/// Each round keeps its own note (ATM-1115): the first's is the summary it opened with, a later one's its `--note-file`
/// (one that says nothing is none); the summary stays as it was, and `show` lists each round's note under it (the
/// first's once, as the summary)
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

/// A dry run says it would add the note (and a new summary); a note file that can't be read refuses the round,
/// writing nothing (ATM-1115)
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

/// A review of files as they are, made with `--file` before CR-471, still reads; its next round is a range or the
/// working copy, named, never files again
#[test]
fn a_review_of_files_made_before_still_reads_and_its_next_round_is_named() {
    use atm_lib::reviews::{self, Actor, NewReview, NewRound, Patch};
    let dir = TestDir::new();
    let mut f = review_folder_in_repository(&dir, tasks(), &repository());
    // Its files, as their change holds them
    let added = |path: &str| {
        format!(
            "diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n@@ -0,0 +1 @@\n+x\n"
        )
    };
    reviews::Reviews::new(&mut reviews::store(f.project().unwrap()).unwrap())
        .create(&NewReview {
            title: "The plan".into(),
            summary: String::new(),
            tasks: Vec::new(),
            author: Some(Actor::from(AGENT)),
            reviewers: Vec::new(),
            baseline: None,
            status: atm_lib::reviews::Status::Waiting,
            first: NewRound {
                kind: atm_lib::reviews::RoundKind::Files,
                submodule: None,
                files: Vec::new(),
                patch: Patch(added("docs/plan.md") + &added("docs/gone.md")),
                by: Actor::from(AGENT),
                note: None,
            },
        })
        .unwrap();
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

/// ATM-1123 (ADR-018 §4.7): a live review is the working copy against its baseline (`--base`, else `HEAD`), with no
/// round and no task; it takes no round, and a base that isn't a commit is refused, writing nothing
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
    // Against HEAD by default: `head`, not `base`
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

/// ATM-1123: a live review named with --baseline is compared with that commit from then on; a dry run says so and
/// writes nothing, and a revision that isn't a commit or a review that isn't live is refused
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

/// ATM-1123: a live review is never approved, so a task under one is never approved in it at done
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

/// The person approves CR-1
fn approve_cr1(f: &mut WorkingFolder) {
    review(
        f,
        &["submit", "CR-1", "--approve", "--agent", "Hakan Serce"],
        TEXT,
    )
    .unwrap();
}

/// ATM-1112: a task in progress whose latest review, of a range, is approved with no commit on the task since is
/// approved in it at done, and said so
#[test]
fn a_task_done_under_an_approval_that_still_counts_is_approved_in_it() {
    use atm_lib::reviews::{self, Actor, NewReview, NewRound, RoundKind, Status};
    let dir = TestDir::new();
    let mut f = review_folder_in_repository(&dir, tasks(), &repository());
    reviews::Reviews::new(&mut reviews::store(f.project().unwrap()).unwrap())
        .create(&NewReview {
            title: "x".into(),
            summary: String::new(),
            tasks: vec![atm_common::TaskHandle::parse("T-1").unwrap()],
            author: Some(Actor::from(AGENT)),
            reviewers: Vec::new(),
            baseline: None,
            status: Status::Waiting,
            first: NewRound {
                kind: RoundKind::Range {
                    base: "a".repeat(40),
                    head: "b".repeat(40),
                },
                submodule: None,
                files: Vec::new(),
                patch: reviews::Patch(String::new()),
                by: Actor::from(AGENT),
                note: None,
            },
        })
        .unwrap();
    approve_cr1(&mut f);
    let state = command::<crate::commands::task::TaskCommand>(&["state", "T-1", "done"]);
    crate::commands::task::run(state, TEXT, &mut f).unwrap();
    let said = printed();
    assert!(said.starts_with("T-1: approved in CR-1\n"), "{said}");
}

/// ATM-1112: an agent's done on a task approved in a range's review, a commit recorded on it since that the range
/// doesn't hold, is refused as stale; a review that can't be read is never in done's way
#[test]
fn an_agents_done_on_a_stale_approval_is_refused_and_an_unreadable_review_isnt_in_the_way() {
    use atm_lib::reviews::{self, Actor, NewReview, NewRound, RoundKind, Status};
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
    // An approved review whose round is in a submodule the project hasn't: passed over, done meets the review mode as
    // with no review
    let dir = TestDir::new();
    let mut f = review_folder_in_repository(&dir, tasks(), &repository());
    reviews::Reviews::new(&mut reviews::store(f.project().unwrap()).unwrap())
        .create(&NewReview {
            title: "x".into(),
            summary: String::new(),
            tasks: vec![atm_common::TaskHandle::parse("T-1").unwrap()],
            author: Some(Actor::from(AGENT)),
            reviewers: Vec::new(),
            baseline: None,
            status: Status::Waiting,
            first: NewRound {
                kind: RoundKind::Range {
                    base: "a".repeat(40),
                    head: "b".repeat(40),
                },
                submodule: Some("vendor/gone".into()),
                files: Vec::new(),
                patch: reviews::Patch(String::new()),
                by: Actor::from(AGENT),
                note: None,
            },
        })
        .unwrap();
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
