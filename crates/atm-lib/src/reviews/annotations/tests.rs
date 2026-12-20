//! ATM-1133: the indexes an annotation reads, from reviews as they are kept: each round's commits and each chain's
//! anchor, case by case; then a line and a file annotated in a project in memory, on atm-vcs's fake repository.

use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};

use atm_common::review::{
    Anchor, BlameOrigin, Chain, ChainId, ReviewHeader, ReviewId, ReviewRef, Round, Status,
};
use atm_common::{Actor, Error, Instant};
use atm_review::MockReviewStore;
use atm_review::code_review::{LineVersion, Owner};
use atm_vcs::fake::{FakeRepository, id};

use super::*;
use crate::reviews::test_support::{HAKAN, project, project_on_keeping, tasks};

fn sha(name: &str) -> String {
    id(name).to_string()
}

fn round(number: u32, kind: RoundKind) -> Round {
    Round {
        number,
        kind,
        submodule: None,
        files: Vec::new(),
        by: Actor::named("claude:1234abcd"),
        at: Instant::parse("2026-12-19T10:00:00Z").unwrap(),
        note: None,
    }
}

fn commit_round(number: u32, name: &str) -> Round {
    round(
        number,
        RoundKind::Commit {
            commit: sha(name),
            version: NonZeroU32::MIN,
        },
    )
}

fn review(baseline: Option<&str>, rounds: Vec<Round>, chains: Vec<Chain>) -> Review {
    let at = Instant::parse("2026-12-19T10:00:00Z").unwrap();
    Review {
        header: ReviewHeader {
            id: ReviewId("r".into()),
            reference: ReviewRef("CR-1".into()),
            number: 1,
            title: "t".into(),
            status: Status::Waiting,
            tasks: Vec::new(),
            author: None,
            reviewers: Vec::new(),
            baseline: baseline.map(id),
            created: at,
            updated: at,
        },
        summary: String::new(),
        chains,
        rounds,
    }
}

const NAMES: &[&str] = &["base", "c1", "c2", "c3", "x"];

fn name(sha: &ObjectId) -> &'static str {
    NAMES.iter().find(|name| id(name) == *sha).unwrap()
}

/// A span as a row: `CR-1.2 c1..c2`, or `CR-1.2 [c1 c2]` for listed commits
fn span_row(span: &RoundSpan) -> String {
    let commits = match &span.commits {
        RoundCommits::Range { start, end } => {
            format!("{}..{}", name(start.object()), name(end.object()))
        }
        RoundCommits::Listed(commits) => format!(
            "[{}]",
            commits
                .iter()
                .map(|c| name(c.object()))
                .collect::<Vec<_>>()
                .join(" ")
        ),
    };
    format!("{}.{} {commits}", span.round.review.0, span.round.round)
}

#[test]
fn each_round_holds_its_commits_in_the_projects_repository() {
    let mut lib = commit_round(7, "x");
    lib.submodule = Some("lib".into());
    let rounds = vec![
        round(
            1,
            RoundKind::Range {
                base: sha("base"),
                head: sha("c1"),
            },
        ),
        // the review's own commits of a range that held other work's: those alone, an odd one left out
        round(
            2,
            RoundKind::Commits {
                base: sha("c1"),
                head: sha("c2"),
                commits: vec![sha("c2"), "not a commit".into()],
            },
        ),
        // a commit round: from where the round before ended
        commit_round(3, "c3"),
        // of no commit: none
        round(4, RoundKind::Working { base: sha("c3") }),
        round(5, RoundKind::Files),
        // a submodule's commits aren't the project's
        lib,
        // a commit atm can't read as one
        round(
            8,
            RoundKind::Range {
                base: sha("c3"),
                head: "HEAD".into(),
            },
        ),
    ];
    let rows: Vec<String> = round_spans(&review(Some("base"), rounds, Vec::new()))
        .iter()
        .map(span_row)
        .collect();
    assert_eq!(rows, ["CR-1.1 base..c1", "CR-1.2 [c2]", "CR-1.3 c2..c3"]);
}

/// A commit review's first round starts at its baseline; with none, it holds nothing atm can say
#[test]
fn a_first_commit_round_starts_at_the_baseline() {
    let first = |baseline| {
        round_spans(&review(baseline, vec![commit_round(1, "c1")], Vec::new()))
            .iter()
            .map(span_row)
            .collect::<Vec<_>>()
    };
    assert_eq!(first(Some("base")), ["CR-1.1 base..c1"]);
    assert_eq!(first(None), Vec::<String>::new());
}

fn chain(id: &str, anchor: Anchor) -> Chain {
    Chain {
        id: ChainId(id.into()),
        anchor,
        comments: Vec::new(),
    }
}

fn anchor(round: Option<u32>, path: Option<&str>, side: Side, lines: Option<(u32, u32)>) -> Anchor {
    Anchor {
        round,
        path: path.map(str::to_owned),
        side,
        lines,
        quote: Some("the line\nand the next".into()),
        origin: None,
    }
}

fn anchor_row(chain: &AnchoredChain) -> String {
    let at = match &chain.anchor {
        code_review::Anchor::Line(o) => format!("line {}:{}:{}", name(&o.commit), o.path, o.line.0),
        code_review::Anchor::Live(at) => format!("live {}:{} {:?}", at.path, at.line.0, at.content),
        code_review::Anchor::File(f) => format!("file {}:{}", name(f.commit.object()), f.path),
        code_review::Anchor::Review => "review".to_owned(),
    };
    format!("{} {}: {at}", chain.chain.review.0, chain.chain.chain.0)
}

#[test]
fn each_chain_points_where_its_anchor_says_and_one_no_commit_has_points_nowhere() {
    let mut on_origin = anchor(Some(1), Some("a.md"), Side::New, Some((2, 3)));
    on_origin.origin = Some(BlameOrigin {
        commit: id("base"),
        path: ProjectPath::parse("a.md").unwrap(),
        line: NonZeroU32::new(2).unwrap(),
    });
    let mut no_quote = anchor(None, Some("b.md"), Side::New, Some((4, 4)));
    no_quote.quote = None;
    let chains = vec![
        chain("c1", on_origin),
        chain("c2", anchor(None, None, Side::New, None)),
        // a whole file: at the commit its round shows that side at; a live review's, at its baseline
        chain("c3", anchor(Some(1), Some("a.md"), Side::New, None)),
        chain("c4", anchor(Some(1), Some("a.md"), Side::Old, None)),
        chain("c5", anchor(None, Some("a.md"), Side::New, None)),
        // a live review's line not committed yet: its line and its first line of text
        chain("c6", anchor(None, Some("b.md"), Side::New, Some((4, 5)))),
        chain("c7", no_quote),
        // lines with no origin: made before 0.52.0, on the old side of the working copy, or on a round it hasn't
        chain("c8", anchor(Some(1), Some("a.md"), Side::New, Some((1, 1)))),
        chain("c9", anchor(None, Some("a.md"), Side::Old, Some((1, 1)))),
        chain("c10", anchor(Some(9), Some("a.md"), Side::New, None)),
        // a path no project has, and no line 0
        chain("c11", anchor(None, Some("/abs"), Side::New, None)),
        chain("c12", anchor(None, Some("b.md"), Side::New, Some((0, 0)))),
    ];
    let rounds = vec![round(
        1,
        RoundKind::Range {
            base: sha("base"),
            head: sha("c1"),
        },
    )];
    let rows: Vec<String> = anchored_chains(&review(Some("x"), rounds, chains))
        .iter()
        .map(anchor_row)
        .collect();
    assert_eq!(
        rows,
        [
            "CR-1 c1: line base:a.md:2",
            "CR-1 c2: review",
            "CR-1 c3: file c1:a.md",
            "CR-1 c4: file base:a.md",
            "CR-1 c5: file x:a.md",
            "CR-1 c6: live b.md:4 \"the line\"",
            "CR-1 c7: live b.md:4 \"\"",
        ]
    );
    // A live review with no baseline: a whole file's chain has no commit
    let live = review(
        None,
        Vec::new(),
        vec![chain("c1", anchor(None, Some("a.md"), Side::New, None))],
    );
    assert_eq!(anchored_chains(&live), Vec::new());
}

/// `base` adds a.md (1 2); ATM-1's `c1` changes line 2
fn history() -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.md", Some(b"1\n2\n"))]);
    repo.commit_on_head("c1", "feat(ATM-1): one", &[("a.md", Some(b"1\ntwo\n"))]);
    repo
}

/// A project on the fake repository whose reviews are CR-1, of `base..c1`, with a chain on line 2 as `c1` wrote it
fn reviewed(repo: &FakeRepository) -> Project {
    let mut on_line = anchor(Some(1), Some("a.md"), Side::New, Some((2, 2)));
    on_line.origin = Some(BlameOrigin {
        commit: id("c1"),
        path: ProjectPath::parse("a.md").unwrap(),
        line: NonZeroU32::new(2).unwrap(),
    });
    let kept = review(
        Some("base"),
        vec![round(
            1,
            RoundKind::Range {
                base: sha("base"),
                head: sha("c1"),
            },
        )],
        vec![chain("c1", on_line)],
    );
    let mut store = MockReviewStore::new();
    store
        .expect_reviews()
        .returning(move || Ok(vec![kept.clone()]));
    store.expect_rewrites().returning(|| Ok(Vec::new()));
    project_on_keeping(
        &tasks(&[]),
        HAKAN,
        repo.handle(),
        Arc::new(Mutex::new(store)),
    )
}

fn shown(at: &str) -> ShownFile {
    ShownFile::Commit(FileVersion {
        commit: CommitId::new(id(at)),
        path: ProjectPath::parse("a.md").unwrap(),
    })
}

#[test]
fn a_line_of_the_project_is_annotated_from_its_reviews() {
    let repo = history();
    let project = reviewed(&repo);
    let two = LineRange::new(LineNumber(2), LineNumber(2)).unwrap();
    let got = annotate_lines(&project, &shown("c1"), two).unwrap();
    let line = &got[0];
    assert_eq!(
        line.owner,
        Some(Owner::Task(atm_common::TaskKey::parse("ATM-1").unwrap()))
    );
    let history: Vec<&str> = line
        .history
        .iter()
        .map(|c| name(c.commit.object()))
        .collect();
    assert_eq!(history, ["c1", "base"]);
    let reviews: Vec<String> = line
        .reviews
        .iter()
        .map(|r| format!("{}.{}", r.review.0, r.round))
        .collect();
    assert_eq!(reviews, ["CR-1.1"]);
    assert_eq!(line.chains.len(), 1);
    assert_eq!(line.chains[0].chain.chain.0, "c1");
    assert_eq!(line.chains[0].version, LineVersion::Current);

    let file = annotate_whole_file(&project, &shown("c1")).unwrap();
    let chains: Vec<usize> = file.lines.iter().map(|l| l.chains.len()).collect();
    assert_eq!(chains, [0, 1]);
}

/// A command's file: its path as the project shows it, at the commit its revision names, else the working copy's
#[test]
fn a_commands_file_is_at_the_commit_its_revision_names_or_the_working_copys() {
    let repo = history();
    let project = reviewed(&repo);
    let cwd = std::path::Path::new(".");
    assert_eq!(
        shown_file(&project, "a.md", None, cwd).unwrap(),
        ShownFile::Working(ProjectPath::parse("a.md").unwrap())
    );
    for at in ["c1", "HEAD"] {
        assert_eq!(
            shown_file(&project, "a.md", Some(at), cwd).unwrap(),
            shown("c1"),
            "{at}"
        );
    }
    assert_eq!(
        shown_file(&project, "a.md", Some("c1^"), cwd).unwrap(),
        shown("base")
    );
    for (path, at) in [("a.md", "nothing"), ("a.md", "-p"), ("../out", "c1")] {
        let refused = shown_file(&project, path, Some(at), cwd).unwrap_err();
        assert!(
            matches!(refused, Error::Invalid(_)),
            "{path} {at}: {refused}"
        );
    }
    let bare = project_without_git();
    assert!(matches!(
        shown_file(&bare, "a.md", None, cwd),
        Err(Error::Refused(_))
    ));
}

fn project_without_git() -> Project {
    project(&tasks(&[]), HAKAN)
}

#[test]
fn lines_are_named_as_one_line_or_a_range_from_one() {
    let named = |text: &str| line_range(text).map(|r| (r.first().0, r.last().0));
    assert_eq!(named("3").unwrap(), (3, 3));
    assert_eq!(named("2-5").unwrap(), (2, 5));
    assert_eq!(named("4-4").unwrap(), (4, 4));
    for wrong in ["", "0", "0-2", "5-2", "a", "2-", "-2", "1-2-3", " 2", "2.5"] {
        let refused = line_range(wrong).unwrap_err();
        assert!(matches!(refused, Error::Invalid(_)), "{wrong:?}");
    }
}

/// Each line in full is a walk of its history: a range past the cap is refused before anything is read, one at it
/// isn't
#[test]
fn at_most_two_hundred_lines_are_annotated_in_full_at_once() {
    let bare = project(&tasks(&[]), HAKAN);
    let range = |last: u32| LineRange::new(LineNumber(1), LineNumber(last)).unwrap();
    let past = annotate_lines(&bare, &shown("c1"), range(MOST_LINES_ANNOTATED + 1)).unwrap_err();
    assert!(matches!(past, Error::TooLarge(_)), "{past}");
    // At the cap: on to the next check, which this project fails as it has no git
    let at = annotate_lines(&bare, &shown("c1"), range(MOST_LINES_ANNOTATED)).unwrap_err();
    assert!(matches!(at, Error::Refused(_)), "{at}");
}

#[test]
fn outside_git_or_with_reviews_that_cant_be_read_nothing_is_annotated() {
    let bare = project(&tasks(&[]), HAKAN);
    let one = LineRange::new(LineNumber(1), LineNumber(1)).unwrap();
    assert!(matches!(
        annotate_lines(&bare, &shown("c1"), one),
        Err(Error::Refused(_))
    ));
    assert!(matches!(
        annotate_whole_file(&bare, &shown("c1")),
        Err(Error::Refused(_))
    ));

    let mut store = MockReviewStore::new();
    store
        .expect_reviews()
        .returning(|| Err(Error::failed("the reviews can't be read")));
    let unread = project_on_keeping(
        &tasks(&[]),
        HAKAN,
        history().handle(),
        Arc::new(Mutex::new(store)),
    );
    let refused = annotate_lines(&unread, &shown("c1"), one).unwrap_err();
    assert!(refused.to_string().contains("can't be read"), "{refused}");
}
