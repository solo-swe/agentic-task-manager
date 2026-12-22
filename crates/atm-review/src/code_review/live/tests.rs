//! ADR-018 §4.7 and §11.1: live chains anchored to the lines a commit takes in, on the fake repository. `base` holds
//! a.md (1 2 3) and o.md; the working copy put `new A` after line 1 and `new B` at the end, and each case commits some
//! of it as `next`. A chain's anchor is written as `line commit:path:n` or `live path:n`.

use atm_common::Error;
use atm_common::review::{ChainId, CommentId};
use atm_common::{Actor, Instant, ProjectPath};
use atm_vcs::fake::{FakeRepository, id};
use atm_vcs::{LineNumber, MockVersionControl};

use super::super::{
    ChainPlace, Comment, CommentContent, CommentKind, CommentState, Markdown, RoundNumber,
};
use super::*;

fn path(p: &str) -> ProjectPath {
    ProjectPath::parse(p).unwrap()
}

fn live(id: &str, file: &str, line: u32, content: &str) -> Chain {
    Chain {
        id: ChainId(id.to_owned()),
        place: ChainPlace {
            anchor: Anchor::Live(LivePosition {
                path: path(file),
                line: LineNumber(line),
                content: content.to_owned(),
            }),
            made_in: RoundNumber::FIRST,
            snippet: None,
        },
        first: Comment {
            content: CommentContent {
                id: CommentId(format!("{id}c")),
                kind: CommentKind::Remark,
                author: Actor::named("Hakan Serce"),
                body: Markdown::new(id),
                state: CommentState::Published,
            },
            at: Instant::parse("2026-12-19T10:00:00Z").unwrap(),
        },
        replies: Vec::new(),
        resolution: None,
    }
}

/// LR-3, its working copy against `base`, with `chains`
fn on_base(chains: Vec<Chain>) -> LiveReview {
    LiveReview {
        identity: super::super::test_support::identity("LR-3"),
        data: super::super::test_support::waiting_data(),
        baseline: CommitId::new(id("base")),
        chains,
    }
}

fn row(chain: &Chain) -> String {
    match &chain.place.anchor {
        Anchor::Line(o) => {
            let name = ["base", "next"]
                .into_iter()
                .find(|n| id(n) == o.commit)
                .unwrap();
            format!("{} line {name}:{}:{}", chain.id.0, o.path, o.line.0)
        }
        Anchor::Live(at) => format!("{} live {}:{}", chain.id.0, at.path, at.line.0),
        other => format!("{} {other:?}", chain.id.0),
    }
}

/// `base`, then `next` changing `files` on it
fn committed(files: &[(&str, Option<&[u8]>)]) -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head(
        "base",
        "base",
        &[("a.md", Some(b"1\n2\n3\n")), ("o.md", Some(b"o\n"))],
    );
    repo.commit_on_head("next", "next", files);
    repo
}

/// The working copy's chains: on `new A` (line 2), on `new B` (line 5), on the old line `2` (now line 3), and on a
/// file never committed
fn chains() -> Vec<Chain> {
    vec![
        live("t1", "a.md", 2, "new A"),
        live("t2", "a.md", 5, "new B"),
        live("t3", "a.md", 3, "2"),
        live("t4", "new.md", 1, "n"),
    ]
}

/// What `next` commits of the working copy, and each chain's anchor after
struct CommitCase {
    case: &'static str,
    file: &'static str,
    text: &'static [u8],
    expected: [&'static str; 4],
}

#[test]
fn a_live_chain_is_anchored_to_its_line_once_a_commit_takes_it_in_and_stays_live_otherwise() {
    let cases = [
        CommitCase {
            case: "both new lines committed whole: one commit, two chains",
            file: "a.md",
            text: b"1\nnew A\n2\n3\nnew B\n",
            expected: [
                "t1 line next:a.md:2",
                "t2 line next:a.md:5",
                "t3 live a.md:3",
                "t4 live new.md:1",
            ],
        },
        CommitCase {
            case: "committed in part: the line left out stays live",
            file: "a.md",
            text: b"1\nnew A\n2\n3\n",
            expected: [
                "t1 line next:a.md:2",
                "t2 live a.md:5",
                "t3 live a.md:3",
                "t4 live new.md:1",
            ],
        },
        CommitCase {
            case: "discarded, another file committed: nothing taken in",
            file: "o.md",
            text: b"o2\n",
            expected: [
                "t1 live a.md:2",
                "t2 live a.md:5",
                "t3 live a.md:3",
                "t4 live new.md:1",
            ],
        },
    ];
    for CommitCase {
        case,
        file,
        text,
        expected,
    } in cases
    {
        let vcs = committed(&[(file, Some(text))]).handle();
        let mut review = on_base(chains());
        reanchor_live(&mut review, &CommitId::new(id("next")), &*vcs).unwrap();
        let got: Vec<String> = review.chains.iter().map(row).collect();
        assert_eq!(got, expected, "{case}");
    }
}

#[test]
fn of_two_lines_of_its_text_the_commit_put_in_a_chain_takes_the_nearest() {
    let vcs = committed(&[("a.md", Some(b"1\n}\n2\n3\n}\n"))]).handle();
    let mut review = on_base(vec![live("t1", "a.md", 4, "}"), live("t2", "a.md", 1, "}")]);
    reanchor_live(&mut review, &CommitId::new(id("next")), &*vcs).unwrap();
    let got: Vec<String> = review.chains.iter().map(row).collect();
    assert_eq!(got, ["t1 line next:a.md:5", "t2 line next:a.md:2"]);
}

#[test]
fn a_new_baseline_leaves_every_anchor_as_it_is() {
    let mut review = on_base(chains());
    review.rebase_on(CommitId::new(id("next")));
    assert_eq!(review.baseline, CommitId::new(id("next")));
    assert_eq!(review.chains, chains());
}

#[test]
fn a_file_version_control_cant_blame_is_its_error() {
    let mut vcs = MockVersionControl::new();
    vcs.expect_file_in()
        .returning(|_, _| Some("1\nnew A\n".to_owned()));
    vcs.expect_line_origins()
        .returning(|_, _| Err(Error::failed("git blame failed")));
    let mut review = on_base(chains());
    let refused = reanchor_live(&mut review, &CommitId::new(id("next")), &vcs).unwrap_err();
    assert!(
        refused.to_string().contains("git blame failed"),
        "{refused}"
    );
}
