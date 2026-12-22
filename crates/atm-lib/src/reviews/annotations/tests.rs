//! ATM-1133: the indexes an annotation reads, from reviews as they are kept: each round's commits and each chain's
//! anchor, case by case; then a line and a file annotated in a project in memory, on atm-vcs's fake repository.

use std::sync::{Arc, Mutex};

use atm_common::review::{ChainId, CommentId, ReviewId, ReviewRef, Status};
use atm_common::{Actor, Error, Instant};
use atm_review::MockReviewStore;
use atm_review::code_review::{
    Anchor, Chain, ChainPlace, CodeReview, CodeVersion, Comment, CommentContent, CommentKind,
    CommitCodeVersion, DiffCodeVersion, LineVersion, LivePosition, LiveReview, Markdown, Owner,
    ReviewData, ReviewIdentity, ReviewTitle, Round, RoundContent, RoundNumber,
};
use atm_vcs::LineOrigin;
use atm_vcs::fake::{FakeRepository, id};
use serde_json::json;

use super::*;
use crate::reviews::test_support::{HAKAN, project, project_on_keeping, tasks};

fn sha(name: &str) -> String {
    id(name).to_string()
}

fn at() -> Instant {
    Instant::parse("2026-12-19T10:00:00Z").unwrap()
}

fn commit(name: &str) -> CommitId {
    CommitId::new(id(name))
}

/// The code at commit `name`
fn at_commit(name: &str) -> Box<dyn CodeVersion> {
    Box::new(CommitCodeVersion {
        commit: commit(name),
    })
}

/// A change stored on commit `base`, or on no files
fn stored(base: Option<&str>) -> Box<dyn CodeVersion> {
    Box::new(DiffCodeVersion {
        base: base.map(commit),
        patch: atm_review::Patch::default(),
    })
}

fn identity() -> ReviewIdentity {
    ReviewIdentity::numbered(ReviewId("r".into()), 1)
}

fn data() -> ReviewData {
    ReviewData {
        title: ReviewTitle::new("t"),
        summary: Markdown::new(""),
        status: Status::Waiting,
        author: None,
        worker: None,
        reviewers: Vec::new(),
        created: at(),
        updated: at(),
    }
}

/// CR-1 ("t"), its work starting at `baseline`, its rounds at `versions` in order, with `chains` (made in round 1)
fn review(
    baseline: Box<dyn CodeVersion>,
    versions: Vec<Box<dyn CodeVersion>>,
    chains: Vec<Chain>,
) -> CodeReview {
    let mut review = CodeReview::starting_at(identity(), data(), Vec::new(), baseline);
    for (number, version) in (1..).zip(versions) {
        review
            .restore_round(Round {
                content: RoundContent {
                    number: RoundNumber::new(number).unwrap(),
                    version,
                    note: Markdown::new(""),
                    by: Actor::named("claude:1234abcd"),
                },
                at: at(),
            })
            .unwrap();
    }
    for chain in chains {
        review.add_chain(chain).unwrap();
    }
    review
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

fn spans(review: CodeReview) -> Vec<String> {
    round_spans(&ReviewModel::Code(review))
        .iter()
        .map(span_row)
        .collect()
}

#[test]
fn each_round_at_a_commit_holds_the_commits_from_where_it_starts() {
    let rounds = vec![
        at_commit("c1"),
        // from where the round before ended
        at_commit("c2"),
        // of no commit: none, nor the round at a commit after it, which starts at no commit
        stored(Some("c2")),
        at_commit("c3"),
        stored(None),
    ];
    assert_eq!(
        spans(review(at_commit("base"), rounds, Vec::new())),
        ["CR-1.1 base..c1", "CR-1.2 c1..c2"]
    );
    // A submodule's commits aren't the project's
    let mut of_lib = review(at_commit("base"), vec![at_commit("c1")], Vec::new());
    of_lib.submodule = Some(ProjectPath::parse("lib").unwrap());
    assert_eq!(spans(of_lib), Vec::<String>::new());
    // A live review has no rounds
    let live = ReviewModel::Live(LiveReview {
        identity: identity(),
        data: data(),
        baseline: commit("base"),
        chains: Vec::new(),
    });
    assert_eq!(round_spans(&live), Vec::new());
}

/// A commit review's first round starts at its baseline; an old review of files reviewed whole starts at none, and
/// holds nothing atm can say
#[test]
fn a_first_commit_round_starts_at_the_baseline() {
    let first = |baseline| spans(review(baseline, vec![at_commit("c1")], Vec::new()));
    assert_eq!(first(at_commit("base")), ["CR-1.1 base..c1"]);
    assert_eq!(first(stored(None)), Vec::<String>::new());
}

/// Hakan's published remark, `body`
fn comment(body: &str) -> Comment {
    Comment {
        content: CommentContent {
            id: CommentId("c1".into()),
            kind: CommentKind::Remark,
            author: Actor::named("Hakan Serce"),
            body: Markdown::new(body),
            state: CommentState::Published,
        },
        at: at(),
    }
}

/// Chain `id` on `anchor`, made in round 1, begun by an empty remark
fn chain(id: &str, anchor: Anchor) -> Chain {
    Chain {
        id: ChainId(id.into()),
        place: ChainPlace {
            anchor,
            made_in: RoundNumber::FIRST,
            snippet: None,
        },
        first: comment(""),
        replies: Vec::new(),
        resolution: None,
    }
}

fn on_line(commit: &str, path: &str, line: u32) -> Anchor {
    Anchor::Line(LineOrigin {
        commit: id(commit),
        path: ProjectPath::parse(path).unwrap(),
        line: LineNumber(line),
    })
}

fn live_line(path: &str, line: u32, content: &str) -> Anchor {
    Anchor::Live(LivePosition {
        path: ProjectPath::parse(path).unwrap(),
        line: LineNumber(line),
        content: content.into(),
    })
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
fn each_published_chain_points_where_its_anchor_says_and_a_code_reviews_uncommitted_line_nowhere() {
    let mut draft = chain("c5", Anchor::Review);
    draft.first.content.state = CommentState::Draft;
    let chains = vec![
        chain("c1", on_line("base", "a.md", 2)),
        chain("c2", Anchor::Review),
        chain(
            "c3",
            Anchor::File(FileVersion {
                commit: commit("c1"),
                path: ProjectPath::parse("a.md").unwrap(),
            }),
        ),
        // lines with no origin: made before 0.52.0, or on the old side of the working copy
        chain("c4", live_line("a.md", 1, "1")),
        // a draft is its author's alone
        draft,
    ];
    let code = review(at_commit("x"), vec![at_commit("c1")], chains);
    let rows: Vec<String> = anchored_chains(&ReviewModel::Code(code))
        .iter()
        .map(anchor_row)
        .collect();
    assert_eq!(
        rows,
        [
            "CR-1 c1: line base:a.md:2",
            "CR-1 c2: review",
            "CR-1 c3: file c1:a.md",
        ]
    );
    // A live review's line not committed yet: its line and its text
    let live = ReviewModel::Live(LiveReview {
        identity: identity(),
        data: data(),
        baseline: commit("x"),
        chains: vec![chain("c6", live_line("b.md", 4, "the line"))],
    });
    let rows: Vec<String> = anchored_chains(&live).iter().map(anchor_row).collect();
    assert_eq!(rows, ["CR-1 c6: live b.md:4 \"the line\""]);
}

/// `base` adds a.md (1 2); ATM-1's `c1` changes line 2
fn history() -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.md", Some(b"1\n2\n"))]);
    repo.commit_on_head("c1", "feat(ATM-1): one", &[("a.md", Some(b"1\ntwo\n"))]);
    repo
}

/// A project on the fake repository whose task ATM-1 is named "The first" and whose reviews are CR-1 ("t"), of
/// `base..c1`, with a chain on line 2 as `c1` wrote it, `said` its comment's text
fn reviewed_saying(repo: &FakeRepository, said: &str) -> Project {
    let mut on_it = chain("c1", on_line("c1", "a.md", 2));
    on_it.first = comment(said);
    let model = ReviewModel::Code(review(
        at_commit("base"),
        vec![at_commit("c1")],
        vec![on_it],
    ));
    let mut store = MockReviewStore::new();
    store
        .expect_list()
        .returning(move |_| Ok(vec![model.clone()]));
    store.expect_rewrites().returning(|| Ok(Vec::new()));
    let task = json!({"id": "ATM-1", "key": "ATM-1", "name": "The first", "type": "feature", "status": "done"});
    project_on_keeping(
        &tasks(&[task]),
        HAKAN,
        repo.handle(),
        Arc::new(Mutex::new(store)),
    )
}

fn reviewed(repo: &FakeRepository) -> Project {
    reviewed_saying(repo, "\n  Is this still needed?  \nMore below.")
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
    let line = &got.lines[0];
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
    // What they name, each once: the task by its name, the review by its title, the chain by its first comment's
    // author and first line of text
    assert_eq!(
        got.tasks,
        [LineTask {
            key: atm_common::TaskKey::parse("ATM-1").unwrap(),
            name: Some("The first".into()),
        }]
    );
    assert_eq!(
        got.reviews,
        [LineReview {
            review: ReviewRef("CR-1".into()),
            title: "t".into(),
        }]
    );
    assert_eq!(
        got.comments,
        [LineComment {
            review: ReviewRef("CR-1".into()),
            chain: ChainId("c1".into()),
            author: "Hakan Serce".into(),
            excerpt: "Is this still needed?".into(),
            resolved: Some(false),
        }]
    );

    let file = annotate_whole_file(&project, &shown("c1")).unwrap();
    let chains: Vec<usize> = file.lines.iter().map(|l| l.chains.len()).collect();
    assert_eq!(chains, [0, 1]);
}

/// A page's ask: lines in full or the file at a glance, at a commit by its full ID or in the working copy; what isn't
/// a path, a full ID or lines refused before anything is read
#[test]
fn a_pages_ask_is_its_lines_in_full_or_its_file_at_a_glance() {
    let mut repo = history();
    repo.file("a.md").data = b"1\ntwo\n".to_vec();
    repo.file("a.md").tracked = true;
    let project = reviewed(&repo);
    let c1 = sha("c1");
    let Annotations::Lines(lines) = annotations(&project, "a.md", Some(&c1), Some("1-2")).unwrap()
    else {
        panic!("lines asked for");
    };
    assert_eq!(lines.lines.len(), 2);
    let Annotations::File(file) = annotations(&project, "a.md", Some(&c1), None).unwrap() else {
        panic!("a file asked for");
    };
    assert_eq!(file.lines.len(), 2);
    assert!(matches!(
        annotations(&project, "a.md", None, None),
        Ok(Annotations::File(_))
    ));
    for (path, at, lines) in [
        ("../a.md", None, None),
        ("a.md", Some("HEAD"), None),
        ("a.md", Some(c1.as_str()), Some("2-1")),
    ] {
        let refused = annotations(&project, path, at, lines).unwrap_err();
        assert!(
            matches!(refused, Error::Invalid(_)),
            "{path} {at:?} {lines:?}: {refused}"
        );
    }
}

/// A comment's first line with text, whole up to the limit, cut with an ellipsis past it; one with no text, empty
#[test]
fn a_comment_is_named_by_its_first_line_cut_at_the_limit() {
    let at_limit = "a".repeat(EXCERPT_CHARS);
    let past = format!("{} b", "é".repeat(EXCERPT_CHARS));
    for (body, wanted) in [
        ("one\ntwo", "one".to_owned()),
        ("\n\n  spaced  \n", "spaced".to_owned()),
        ("", String::new()),
        (at_limit.as_str(), at_limit.clone()),
        (past.as_str(), format!("{}…", "é".repeat(EXCERPT_CHARS - 1))),
    ] {
        assert_eq!(excerpt(body), wanted, "{body:?}");
        assert!(excerpt(body).chars().count() <= EXCERPT_CHARS);
    }
}

/// A task the project hasn't is named by its key alone; a chain in a review the store doesn't list isn't named, nor is
/// the review
#[test]
fn what_the_project_hasnt_is_left_unnamed() {
    let repo = history();
    let project = project_on_keeping(&tasks(&[]), HAKAN, repo.handle(), {
        let mut store = MockReviewStore::new();
        store.expect_list().returning(|_| Ok(Vec::new()));
        store.expect_rewrites().returning(|| Ok(Vec::new()));
        Arc::new(Mutex::new(store))
    });
    let two = LineRange::new(LineNumber(2), LineNumber(2)).unwrap();
    let got = annotate_lines(&project, &shown("c1"), two).unwrap();
    assert_eq!(got.tasks.len(), 1);
    assert_eq!(got.tasks[0].name, None);
    assert_eq!((got.reviews.len(), got.comments.len()), (0, 0));
    // A chain on the line indexed, its review no longer listed: on the line, unnamed
    let gone = reviewed(&repo);
    let mut indexes = CodeIndexes::of(&gone, &*repo.handle()).unwrap();
    indexes.listed.clear();
    let line =
        code_review::annotate(&shown("c1"), two, &indexes.annotator(&*repo.handle())).unwrap();
    let named = indexes.named(&gone, line);
    assert_eq!(named.lines[0].chains.len(), 1);
    assert_eq!(named.comments, Vec::new());
    assert_eq!(named.reviews, Vec::new());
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
        .expect_list()
        .returning(|_| Err(Error::failed("the reviews can't be read")));
    let unread = project_on_keeping(
        &tasks(&[]),
        HAKAN,
        history().handle(),
        Arc::new(Mutex::new(store)),
    );
    let refused = annotate_lines(&unread, &shown("c1"), one).unwrap_err();
    assert!(refused.to_string().contains("can't be read"), "{refused}");
}
