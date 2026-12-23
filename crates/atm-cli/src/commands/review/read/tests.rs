//! Reading the reviews on a project whose version control is a fake repository and whose reviews are kept in memory:
//! the list and its filters, a review shown with each kind of round, a round's diff, and the comments as JSON; a review
//! atm can't read listed as such, on a project in a folder of the test's own.

use atm_common::ObjectId;
use atm_common::test_dir::TestDir;
use atm_lib::FakeRepository;
use atm_lib::reviews::{
    self, Actor, CodeReview, CodeVersion, CommitCodeVersion, CommitId, DiffCodeVersion, Increment,
    Markdown, Patch, Reviews, Status,
};
use serde_json::{Value, json};

use super::super::super::test_project::{
    AGENT, JSON, TEXT, command, printed, printed_err, project_folder_in,
    review_folder_in_repository,
};
use super::super::{ReviewCommand, run};
use crate::commands::{Context, WorkingFolder};

const PERSON: &str = "Hakan Serce";

/// `src/a.rs` one line at `base`, another at `head` (`HEAD`), then a third at `next`
fn repository() -> FakeRepository {
    let mut repository = FakeRepository::with_files(&[("src/a.rs", "three\n")]);
    repository.commit_on_head("base", "base", &[("src/a.rs", Some(b"one\n".as_slice()))]);
    repository.commit_on_head("head", "change", &[("src/a.rs", Some(b"two\n".as_slice()))]);
    repository
}

fn tasks() -> Value {
    json!([
        {"id": "T-1", "name": "One", "type": "feature", "status": "in_progress", "started_by": AGENT},
        {"id": "T-2", "name": "Two", "type": "feature", "status": "in_progress", "started_by": AGENT}
    ])
}

fn review(f: &mut WorkingFolder, words: &[&str], ctx: Context) -> String {
    run(command::<ReviewCommand>(words), ctx, f).unwrap_or_else(|e| panic!("{words:?}: {e}"));
    printed()
}

/// A full ID of `c` repeated
fn id(c: &str) -> ObjectId {
    ObjectId::parse(&c.repeat(40)).unwrap()
}

/// A change stored on `base` (none: files as they are), saying nothing
fn stored(base: Option<&str>) -> Box<dyn CodeVersion> {
    Box::new(DiffCodeVersion {
        base: base.map(|c| CommitId::new(id(c))),
        patch: Patch(String::new()),
    })
}

/// A review titled `title` of T-2 by no one known yet, decided by anyone, its work starting at `baseline`, and its
/// first round, the person's, at `version`
fn new_review(
    title: &str,
    version: Box<dyn CodeVersion>,
    baseline: Option<&str>,
) -> (CodeReview, Increment) {
    let data = reviews::review_data(title, "", Status::Draft, None, Vec::new());
    let tasks = vec![atm_common::TaskHandle::parse("T-2").unwrap()];
    let base = baseline.map(id);
    let review = reviews::new_code_review(data, tasks, reviews::baseline_at(base.as_ref()));
    let first = Increment {
        version,
        submodule: None,
        note: Markdown::new(""),
        by: Actor::from(PERSON),
    };
    (review, first)
}

/// Opens `new` on `f`'s project, as its reviews' rules open one
fn open(f: &mut WorkingFolder, (review, first): (CodeReview, Increment)) {
    let mut store = reviews::store(f.project().unwrap()).unwrap();
    Reviews::new(&mut store).create(review, &first).unwrap();
}

/// Two reviews: CR-1 of T-1 by the agent, decided by the person, about "the parser"; CR-2 of T-2 by no one known yet,
/// decided by anyone
fn two_reviews(dir: &TestDir) -> WorkingFolder<'_> {
    let mut f = review_folder_in_repository(dir, tasks(), &repository());
    review(
        &mut f,
        &[
            "create",
            "--title",
            "The parser",
            "--task",
            "T-1",
            "--range",
            "base..head",
            "--reviewer",
            PERSON,
        ],
        TEXT,
    );
    open(&mut f, new_review("Other", stored(None), None));
    f
}

#[test]
fn the_list_is_every_review_newest_first_or_those_the_filters_keep() {
    let dir = TestDir::new();
    let mut f = two_reviews(&dir);
    assert_eq!(
        review(&mut f, &["list"], TEXT),
        "CR-2 · draft · Other · T-2\nCR-1 · waiting · The parser · T-1\n"
    );
    assert_eq!(
        review(&mut f, &["list", "--task", "T-1"], TEXT),
        "CR-1 · waiting · The parser · T-1\n"
    );
    assert_eq!(
        review(&mut f, &["list", "--task", "no such"], TEXT),
        "No reviews.\n"
    );
    assert_eq!(
        review(&mut f, &["list", "--status", "draft"], TEXT),
        "CR-2 · draft · Other · T-2\n"
    );
    assert_eq!(
        review(&mut f, &["list", "--search", "PARSER"], TEXT),
        "CR-1 · waiting · The parser · T-1\n"
    );
    assert_eq!(
        review(&mut f, &["list", "--search", "parser nope"], TEXT),
        "No reviews.\n"
    );
    // Mine: the agent opened CR-1; the person decides it
    assert_eq!(
        review(&mut f, &["list", "--mine"], TEXT),
        "CR-1 · waiting · The parser · T-1\n"
    );
    let listed: Value = serde_json::from_str(&review(&mut f, &["list"], JSON)).unwrap();
    assert_eq!(listed.as_array().map(Vec::len), Some(2));
    assert_eq!(listed[0]["branch"], Value::Null);
    assert!(run(command(&["list", "--status", "nope"]), TEXT, &mut f).is_err());
}

#[test]
fn a_search_reads_the_comments_and_a_folder_projects_reviews_from_its_folder() {
    let dir = TestDir::new();
    let mut f = two_reviews(&dir);
    review(
        &mut f,
        &["comment", "CR-2", "--body", "A tokenizer question"],
        TEXT,
    );
    assert_eq!(
        review(&mut f, &["list", "--search", "tokenizer"], TEXT),
        "CR-2 · draft · Other · T-2\n"
    );
    // A project in a folder: its reviews in its own copy's task folder
    let folder = TestDir::new();
    let mut f = project_folder_in(&folder);
    open(&mut f, new_review("On disk", stored(None), None));
    assert_eq!(
        review(&mut f, &["list", "--search", "disk"], TEXT),
        "CR-1 · draft · On disk · T-2\n"
    );
}

/// A change stored on its base (a round of own commits, from an atm before ADR-018, is kept so) says its base
#[test]
fn a_change_stored_on_its_base_says_its_base() {
    let dir = TestDir::new();
    let mut f = two_reviews(&dir);
    open(&mut f, new_review("Commits", stored(Some("a")), Some("a")));
    let shown = review(&mut f, &["show", "CR-3"], TEXT);
    assert!(
        shown.contains("round 1 · uncommitted, on aaaaaaa · "),
        "{shown}"
    );
}

/// ATM-1071: a commit round says its commit, its start being the round before's
#[test]
fn a_commit_round_says_its_commit() {
    let dir = TestDir::new();
    let mut f = two_reviews(&dir);
    let commit = Box::new(CommitCodeVersion {
        commit: CommitId::new(id("c")),
    });
    open(&mut f, new_review("Commit", commit, Some("a")));
    let shown = review(&mut f, &["show", "CR-3"], TEXT);
    assert!(shown.contains("round 1 · at ccccccc · "), "{shown}");
}

#[test]
fn a_review_atm_cant_read_is_listed_as_such() {
    let dir = TestDir::new();
    dir.with_file(
        ".agentic-task-manager/reviews/CR-4-abcd/review.md",
        "not a header",
    );
    let mut f = project_folder_in(&dir);
    let listed = review(&mut f, &["list"], TEXT);
    assert!(
        listed.starts_with("No reviews.\nCR-4 (CR-4-abcd): can't be read: "),
        "{listed}"
    );
    // With --json, on stderr: the list stays an array
    run(command(&["list"]), JSON, &mut f).unwrap();
    let err = printed_err();
    assert!(
        err.starts_with("atm: CR-4 (CR-4-abcd): can't be read: "),
        "{err}"
    );
}

#[test]
fn a_review_is_shown_with_who_decides_it_and_each_rounds_kind() {
    let dir = TestDir::new();
    let mut f = two_reviews(&dir);
    let shown = review(&mut f, &["show", "CR-2"], TEXT);
    assert!(
        shown.contains("  by nobody yet (an agent's first round names them) · decided by anyone but its author · "),
        "{shown}"
    );
    assert!(
        shown.contains("round 1 · files as they are · 0 file(s)"),
        "{shown}"
    );
    let shown = review(&mut f, &["show", "CR-1"], TEXT);
    assert!(
        shown.contains(&format!("  by {AGENT} · decided by {PERSON} · ")),
        "{shown}"
    );
    // A live review: the working copy against its baseline, no round (ATM-1123)
    review(&mut f, &["live", "--title", "Live", "--base", "base"], TEXT);
    let shown = review(&mut f, &["show", "CR-3"], TEXT);
    assert!(shown.contains("\n  the working copy against "), "{shown}");
    assert!(!shown.contains("round 1"), "{shown}");
}

#[test]
fn a_rounds_diff_is_the_change_from_the_base_or_since_another_round() {
    let dir = TestDir::new();
    let mut f = two_reviews(&dir);
    let diff = review(&mut f, &["show", "CR-1", "--round", "1"], TEXT);
    assert!(diff.contains("src/a.rs") && diff.contains("+two"), "{diff}");
    review(&mut f, &["round", "CR-1", "--range", "base.."], TEXT);
    let since: Value = serde_json::from_str(&review(
        &mut f,
        &["show", "CR-1", "--round", "2", "--against", "1"],
        JSON,
    ))
    .unwrap();
    assert_eq!(
        (&since["review"], &since["round"], &since["against"]),
        (&json!("CR-1"), &json!(2), &json!(1))
    );
    assert!(since["diff"].is_string(), "{since}");
}

#[test]
fn the_comments_as_json_are_the_chains() {
    let dir = TestDir::new();
    let mut f = two_reviews(&dir);
    review(
        &mut f,
        &["comment", "CR-1", "--body", "Why?", "--agent", PERSON],
        TEXT,
    );
    let chains: Value = serde_json::from_str(&review(&mut f, &["comments", "CR-1"], JSON)).unwrap();
    assert_eq!(chains.as_array().map(Vec::len), Some(1), "{chains}");
}

/// ATM-1130: the line `atm review comments` prints for where a chain stands in the latest round, per kind of
/// placement
#[test]
fn where_a_chain_stands_is_one_line_per_kind_of_placement() {
    use atm_lib::review_pages::{ChainStanding, CommentOrigin, ViewPlacement};
    let made = Some(CommentOrigin {
        round: 1,
        lines: Some((2, 3)),
    });
    let at = |placed, drifted, path: Option<&str>, outdated_by: Option<&str>| ChainStanding {
        chain: atm_common::review::ChainId("t1".into()),
        round: 4,
        placement: ViewPlacement {
            placed,
            drifted,
            in_view: true,
            path: path.map(String::from),
            outdated_by: outdated_by.map(String::from),
        },
    };
    let cases: [(ChainStanding, Option<&str>, Option<&str>); 7] = [
        (
            at(Some((5, 5)), None, None, None),
            Some("a.rs"),
            Some("  t1: on a.rs, line 5 in round 4"),
        ),
        (
            at(Some((5, 6)), None, Some("b.rs"), None),
            Some("a.rs"),
            Some("  t1: on b.rs, lines 5-6 in round 4"),
        ),
        (
            at(None, made, None, Some("0123456789abcdef")),
            Some("a.rs"),
            Some(
                "  t1: outdated in round 4: commit 0123456789ab changed its line (made on round 1, lines 2-3)",
            ),
        ),
        (
            at(Some((7, 8)), made, None, None),
            Some("a.rs"),
            Some(
                "  t1: its text changed: last on a.rs, lines 7-8 in round 4 (made on round 1, lines 2-3)",
            ),
        ),
        (
            at(None, made, None, None),
            Some("a.rs"),
            Some("  t1: not found in round 4 (made on round 1, lines 2-3)"),
        ),
        // A whole file's, and the review's: where they were made
        (at(None, None, None, None), Some("a.rs"), None),
        (at(Some((1, 1)), None, None, None), None, None),
    ];
    for (found, path, line) in cases {
        assert_eq!(
            super::super::read::standing("t1", path, &found).as_deref(),
            line
        );
    }
}

/// ATM-1129: `atm review show --round` lists each file's lines the review's tasks wrote, in runs: added, deleted, both,
/// the whole file where none of its changes could say, another task's file
#[test]
fn the_reviews_lines_are_one_line_a_file_in_runs() {
    use atm_lib::review_pages::ReviewLines;
    let file = |in_review: bool, added: &[u32], deleted: &[u32]| ReviewLines {
        in_review,
        added: added.to_vec(),
        deleted: deleted.to_vec(),
    };
    let lines = std::collections::BTreeMap::from([
        ("a.rs".to_owned(), file(true, &[1, 2, 3, 7], &[])),
        ("b.rs".to_owned(), file(true, &[], &[4])),
        ("c.rs".to_owned(), file(true, &[5, 6], &[5, 9, 10])),
        ("d.bin".to_owned(), file(true, &[], &[])),
        ("e.rs".to_owned(), file(false, &[], &[])),
    ]);
    assert_eq!(
        super::super::read::review_lines_text(&lines),
        "This review's lines (its tasks'):\n  a.rs: lines 1-3, 7\n  b.rs: deleted 4\n  c.rs: lines 5-6; deleted 5, \
         9-10\n  d.bin: the whole file\n  e.rs: another task's\n"
    );
}
