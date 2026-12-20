//! `atm code annotate` on a project in memory whose history is a fake repository: the target it reads, what it says of
//! a line and of a file, its JSON, and each way a line's annotation reads (owners, rounds, chains current and earlier).

use atm_common::{ObjectId, TaskKey};
use atm_lib::FakeRepository;
use atm_lib::reviews::{
    ChainRef, LineChain, LineChange, LineComment, LineNumber, LineReview, LineSummary, LineTask,
    ReviewRef, RoundNumber,
};
use serde_json::json;

use super::super::test_project::{
    JSON, TEXT, command, folder_in_repository, printed, printed_json,
};
use super::*;

/// `base` adds a.md (1 2); `c1`, ATM-1's by its subject, changes line 2
fn repository() -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.md", Some(b"1\n2\n"))]);
    repo.commit_on_head("c1", "feat(ATM-1): one", &[("a.md", Some(b"1\ntwo\n"))]);
    repo
}

fn short_of(repo: &FakeRepository, name: &str) -> String {
    repo.names[name].as_str()[..7].to_owned()
}

fn annotate(words: &[&str], ctx: Context) -> Result<()> {
    let repo = repository();
    let mut folder = folder_in_repository(json!([]), &repo);
    let mut all = vec!["annotate"];
    all.extend_from_slice(words);
    run(command::<CodeCommand>(&all), ctx, &mut folder)
}

#[test]
fn a_file_is_said_a_line_each_by_the_task_that_wrote_it() {
    let repo = repository();
    annotate(&["a.md", "--at", "c1"], TEXT).unwrap();
    let base = short_of(&repo, "base");
    assert_eq!(
        printed(),
        format!("a.md:1  {base} (no task)\na.md:2  ATM-1\n")
    );
}

#[test]
fn a_line_is_said_in_full_with_every_commit_that_changed_it() {
    let repo = repository();
    annotate(&["a.md:2", "--at", "c1"], TEXT).unwrap();
    let (c1, base) = (short_of(&repo, "c1"), short_of(&repo, "base"));
    assert_eq!(
        printed(),
        format!(
            "a.md:2  ATM-1\n  changed by: {c1} ATM-1, {base} {base} (no task)\n  reviewed in: none\n  comments: none\n"
        )
    );
}

#[test]
fn with_json_it_prints_atm_libs_annotation() {
    annotate(&["a.md:1-2", "--at", "c1"], JSON).unwrap();
    let lines = printed_json();
    assert_eq!(lines["lines"].as_array().map(Vec::len), Some(2));
    assert_eq!(lines["lines"][1]["owner"], json!({"Task": "ATM-1"}));
    annotate(&["a.md", "--at", "c1"], JSON).unwrap();
    let file = printed_json();
    assert_eq!(file["lines"].as_array().map(Vec::len), Some(2));
    assert_eq!(file["file_chains"], json!([]));
}

#[test]
fn what_cant_be_annotated_is_refused() {
    for words in [
        vec!["a.md:0"],
        vec!["a.md:3-1"],
        vec!["a.md:1-300", "--at", "c1"],
        vec!["a.md", "--at", "nothing"],
    ] {
        assert!(annotate(&words, TEXT).is_err(), "{words:?}");
    }
}

#[test]
fn lines_follow_the_last_colon_only_when_they_are_numbers() {
    let target = |text| {
        target_of(text).map(|(path, lines)| (path, lines.map(|l| (l.first().0, l.last().0))))
    };
    assert_eq!(target("a.md").unwrap(), ("a.md", None));
    assert_eq!(target("a.md:3").unwrap(), ("a.md", Some((3, 3))));
    assert_eq!(target("a.md:2-5").unwrap(), ("a.md", Some((2, 5))));
    assert_eq!(target("x:y/a.md").unwrap(), ("x:y/a.md", None));
    assert_eq!(target("a.md:").unwrap(), ("a.md:", None));
    assert_eq!(target(":4").unwrap(), (":4", None));
    assert!(target("a.md:0").is_err());
    assert!(target("a.md:4-2").is_err());
}

fn commit(digit: char) -> CommitId {
    CommitId::new(ObjectId::parse(&digit.to_string().repeat(40)).unwrap())
}

fn chain(review: &str, id: &str) -> ChainRef {
    ChainRef {
        review: ReviewRef(review.into()),
        chain: atm_common::review::ChainId(id.into()),
    }
}

fn round(review: &str, n: u32) -> RoundRef {
    RoundRef {
        review: ReviewRef(review.into()),
        round: RoundNumber::new(n).unwrap(),
    }
}

/// Each owner, rounds, and chains on the line as it is and on an earlier version
#[test]
fn a_lines_owners_rounds_and_chains_each_read_as_a_person_would() {
    let task = Owner::Task(TaskKey::parse("ATM-7").unwrap());
    let line = LineAnnotation {
        line: LineNumber(4),
        origin: None,
        owner: Some(task.clone()),
        history: vec![
            LineChange {
                commit: commit('a'),
                owner: task.clone(),
            },
            LineChange {
                commit: commit('b'),
                owner: Owner::Baseline,
            },
            LineChange {
                commit: commit('c'),
                owner: Owner::Unknown(commit('c')),
            },
        ],
        reviews: vec![round("CR-2", 1), round("CR-3", 2)],
        chains: vec![
            LineChain {
                chain: chain("CR-2", "c1"),
                version: LineVersion::Current,
            },
            LineChain {
                chain: chain("CR-3", "c4"),
                version: LineVersion::Earlier {
                    changed_by: commit('a'),
                },
            },
        ],
    };
    // Named: ATM-7, CR-2 and its chain; not CR-3 nor its chain
    let named = LineAnnotations {
        lines: vec![line.clone()],
        tasks: vec![LineTask {
            key: TaskKey::parse("ATM-7").unwrap(),
            name: Some("Seven".into()),
        }],
        reviews: vec![LineReview {
            review: ReviewRef("CR-2".into()),
            title: "The second".into(),
        }],
        comments: vec![LineComment {
            review: ReviewRef("CR-2".into()),
            chain: atm_common::review::ChainId("c1".into()),
            author: "Hakan Serce".into(),
            excerpt: "Is this needed?".into(),
            resolved: Some(false),
        }],
    };
    assert_eq!(
        line_in_full("x.rs", &line, &named),
        [
            "x.rs:4  ATM-7 (Seven)",
            "  changed by: aaaaaaa ATM-7, bbbbbbb baseline, ccccccc ccccccc (no task)",
            "  reviewed in: CR-2 round 1 (The second), CR-3 round 2",
            "  comments:",
            "    CR-2 c1, Hakan Serce: Is this needed?",
            "    CR-3 c4 (on an earlier version, changed by aaaaaaa)",
        ]
    );
    // Not committed, nothing on it; a task with no name is its key alone
    let bare = LineAnnotation {
        owner: None,
        history: Vec::new(),
        reviews: Vec::new(),
        chains: Vec::new(),
        ..line
    };
    let mut unnamed = named.clone();
    unnamed.tasks[0].name = None;
    assert_eq!(
        line_in_full("x.rs", &bare, &unnamed),
        [
            "x.rs:4  not committed",
            "  changed by: none",
            "  reviewed in: none",
            "  comments: none",
        ]
    );
    assert_eq!(named_owner(Some(&task), &unnamed), "ATM-7");
}

/// A file at a glance: each line's owner, rounds and chains on one line, then the comments on the whole file
#[test]
fn a_file_at_a_glance_is_a_line_each_then_its_own_comments() {
    let task = Owner::Task(TaskKey::parse("ATM-7").unwrap());
    let file = FileAnnotation {
        lines: vec![
            LineSummary {
                line: LineNumber(1),
                origin: None,
                owner: Some(task),
                reviews: vec![round("CR-2", 1)],
                chains: vec![chain("CR-2", "c1")],
            },
            LineSummary {
                line: LineNumber(2),
                origin: None,
                owner: None,
                reviews: Vec::new(),
                chains: Vec::new(),
            },
        ],
        file_chains: vec![chain("CR-5", "c2"), chain("CR-6", "c9")],
    };
    assert_eq!(
        file_at_a_glance("x.rs", &file),
        [
            "x.rs:1  ATM-7  reviewed in CR-2 round 1  comments CR-2 c1",
            "x.rs:2  not committed",
            "x.rs  comments on the whole file: CR-5 c2, CR-6 c9",
        ]
    );
}
