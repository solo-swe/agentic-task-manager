use atm_common::Error;
use atm_vcs::MockVersionControl;
use atm_vcs::fake::{FakeRepository, id};

use super::*;
use crate::code_review::{CommitPair, HistoryEdit, LineMoves, LivePosition, RewriteSource};

fn commit(name: &str) -> CommitId {
    CommitId::new(id(name))
}

fn path(p: &str) -> ProjectPath {
    ProjectPath::parse(p).unwrap()
}

fn lines(first: u32, last: u32) -> LineRange {
    LineRange::new(LineNumber(first), LineNumber(last)).unwrap()
}

fn origin(at: &str, file: &str, line: u32) -> LineOrigin {
    LineOrigin {
        commit: id(at),
        path: path(file),
        line: LineNumber(line),
    }
}

fn at(at: &str, file: &str) -> ShownFile {
    ShownFile::Commit(FileVersion {
        commit: commit(at),
        path: path(file),
    })
}

fn round(review: &str, n: u32) -> RoundRef {
    RoundRef {
        review: ReviewRef(review.to_owned()),
        round: RoundNumber::new(n).unwrap(),
    }
}

fn chain(name: &str) -> ChainRef {
    ChainRef {
        review: ReviewRef("CR-9".to_owned()),
        chain: ChainId(name.to_owned()),
    }
}

const NAMES: &[&str] = &["base", "t1", "t2", "mv", "old"];

fn name(sha: &atm_common::ObjectId) -> &'static str {
    NAMES.iter().find(|name| id(name) == *sha).unwrap()
}

fn owner_row(owner: &Owner) -> String {
    match owner {
        Owner::Task(task) => task.to_string(),
        Owner::Unknown(commit) => format!("?{}", name(commit.object())),
        Owner::Baseline => "baseline".to_owned(),
    }
}

fn origin_row(origin: Option<&LineOrigin>) -> String {
    origin.map_or_else(
        || "new".to_owned(),
        |o| format!("{}:{}:{}", name(&o.commit), o.path, o.line.0),
    )
}

fn rounds_row(rounds: &[RoundRef]) -> String {
    rounds
        .iter()
        .map(|r| format!("{}.{}", r.review.0, r.round.index() + 1))
        .collect::<Vec<_>>()
        .join(" ")
}

fn row(a: &LineAnnotation) -> String {
    let history = a
        .history
        .iter()
        .map(|change| {
            format!(
                "{} {}",
                name(change.commit.object()),
                owner_row(&change.owner)
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let chains = a
        .chains
        .iter()
        .map(|c| match &c.version {
            LineVersion::Current => c.chain.chain.0.clone(),
            LineVersion::Earlier { changed_by } => {
                format!(
                    "{} earlier by {}",
                    c.chain.chain.0,
                    name(changed_by.object())
                )
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    let owner = a.owner.as_ref().map_or_else(|| "-".to_owned(), owner_row);
    format!(
        "{} {} {owner} | {history} | {} | {chains}",
        a.line.0,
        origin_row(a.origin.as_ref()),
        rounds_row(&a.reviews)
    )
}

fn summary_row(s: &LineSummary) -> String {
    let chains = s
        .chains
        .iter()
        .map(|c| c.chain.0.clone())
        .collect::<Vec<_>>()
        .join(", ");
    let owner = s.owner.as_ref().map_or_else(|| "-".to_owned(), owner_row);
    format!(
        "{} {} {owner} | {} | {chains}",
        s.line.0,
        origin_row(s.origin.as_ref()),
        rounds_row(&s.reviews)
    )
}

fn history() -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.md", Some(b"1\n2\n3\n"))]);
    repo.commit_on_head("t1", "feat(ATM-1): one", &[("a.md", Some(b"1\ntwo\n3\n"))]);
    repo.commit_on_head(
        "t2",
        "feat(ATM-2): two",
        &[("a.md", Some(b"1\nTWO\n3\n4\n"))],
    );
    repo.commit_on_head(
        "mv",
        "feat(ATM-3): move",
        &[("a.md", None), ("b.md", Some(b"1\nTWO\n3\n4\n"))],
    );
    repo.commit("old", &[("a.md", b"1\nTWO, before the rebase\n3\n4\n")]);
    repo.commits.get_mut(&id("old")).unwrap().parent = Some(id("t1"));
    let working = repo.file("b.md");
    working.data = b"1\nTWO\n3\n4\nnew\n".to_vec();
    working.tracked = true;
    repo
}

fn rounds() -> Vec<RoundSpan> {
    let range = |review: &str, n: u32, start: &str, end: &str| RoundSpan {
        round: round(review, n),
        commits: RoundCommits::Range {
            start: commit(start),
            end: commit(end),
        },
    };
    vec![
        range("CR-1", 1, "base", "t1"),
        range("CR-2", 1, "t1", "t2"),
        range("CR-2", 2, "t2", "mv"),
        range("CR-3", 1, "base", "t2"),
        range("CR-4", 1, "t1", "old"),
        RoundSpan {
            round: round("CR-5", 1),
            commits: RoundCommits::Listed(vec![commit("mv")]),
        },
    ]
}

fn rebase() -> Rewrite {
    Rewrite {
        source: RewriteSource::Hook {
            edit: HistoryEdit::Rebase,
        },
        pairs: vec![CommitPair {
            old: commit("old"),
            new: Some(commit("t2")),
            line_moves: LineMoves::default(),
        }],
    }
}

fn chains() -> ChainIndex {
    let on = |name: &str, anchor: Anchor| AnchoredChain {
        chain: chain(name),
        anchor,
    };
    ChainIndex::build([
        on("now", Anchor::Line(origin("t2", "a.md", 2))),
        on("one", Anchor::Line(origin("t1", "a.md", 2))),
        on("two", Anchor::Line(origin("base", "a.md", 2))),
        on("stale", Anchor::Line(origin("old", "a.md", 2))),
        on("top", Anchor::Line(origin("base", "a.md", 1))),
        on(
            "file",
            Anchor::File(FileVersion {
                commit: commit("mv"),
                path: path("b.md"),
            }),
        ),
        on(
            "typed",
            Anchor::Live(LivePosition {
                path: path("b.md"),
                line: LineNumber(5),
                content: "new".to_owned(),
            }),
        ),
        on("review", Anchor::Review),
    ])
}

struct Project {
    vcs: atm_vcs::Vcs,
    owners: CommitOwners,
    reviews: ReviewIndex,
    chains: ChainIndex,
}

impl Project {
    fn new() -> Self {
        let vcs = history().handle();
        let reviews = ReviewIndex::build(&rounds(), &*vcs, &[rebase()]);
        Self {
            vcs,
            owners: CommitOwners::default(),
            reviews,
            chains: chains(),
        }
    }

    fn annotator(&self) -> Annotator<'_> {
        Annotator {
            vcs: &*self.vcs,
            owners: &self.owners,
            reviews: &self.reviews,
            chains: &self.chains,
        }
    }
}

#[test]
fn the_review_index_lists_each_commits_rounds_a_rebased_commits_under_its_new_id_too() {
    let project = Project::new();
    let cases = [
        ("base", ""),
        ("t1", "CR-1.1 CR-3.1"),
        ("t2", "CR-2.1 CR-3.1 CR-4.1"),
        ("old", "CR-4.1"),
        ("mv", "CR-2.2 CR-5.1"),
    ];
    for (name, expected) in cases {
        assert_eq!(
            rounds_row(project.reviews.rounds_of(&commit(name))),
            expected,
            "{name}"
        );
    }
    let again = Rewrite {
        pairs: vec![CommitPair {
            old: commit("t2"),
            new: Some(commit("mv")),
            line_moves: LineMoves::default(),
        }],
        ..rebase()
    };
    let dropped = Rewrite {
        pairs: vec![CommitPair {
            old: commit("mv"),
            new: None,
            line_moves: LineMoves::default(),
        }],
        ..rebase()
    };
    let vcs = history().handle();
    let chained = ReviewIndex::build(&rounds()[4..5], &*vcs, &[rebase(), again, dropped]);
    assert_eq!(rounds_row(chained.rounds_of(&commit("mv"))), "CR-4.1");
}

#[test]
fn a_round_version_control_cant_list_is_left_out_and_the_others_indexed() {
    let gone = RoundSpan {
        round: round("CR-9", 1),
        commits: RoundCommits::Range {
            start: commit("gone"),
            end: commit("t2"),
        },
    };
    let vcs = history().handle();
    let index = ReviewIndex::build(&[gone, rounds()[0].clone()], &*vcs, &[]);
    assert_eq!(rounds_row(index.rounds_of(&commit("t1"))), "CR-1.1");
    assert_eq!(rounds_row(index.rounds_of(&commit("t2"))), "");
    let mut repo = history();
    repo.unlisted_history = true;
    assert_eq!(
        ReviewIndex::build(&rounds()[..5], &*repo.handle(), &[]),
        ReviewIndex::default()
    );
}

#[test]
fn each_line_is_annotated_with_its_task_its_history_its_reviews_and_its_chains() {
    let project = Project::new();
    let cases: &[(ShownFile, (u32, u32), &[&str])] = &[
        (
            at("mv", "b.md"),
            (2, 2),
            &[
                "2 t2:a.md:2 ATM-2 | t2 ATM-2, t1 ATM-1, base ?base | CR-2.1 CR-3.1 CR-4.1 CR-1.1 | now, one earlier by t2, two earlier by t1",
            ],
        ),
        (
            at("mv", "b.md"),
            (1, 4),
            &[
                "1 base:a.md:1 ?base | base ?base |  | top",
                "2 t2:a.md:2 ATM-2 | t2 ATM-2, t1 ATM-1, base ?base | CR-2.1 CR-3.1 CR-4.1 CR-1.1 | now, one earlier by t2, two earlier by t1",
                "3 base:a.md:3 ?base | base ?base |  | ",
                "4 t2:a.md:4 ATM-2 | t2 ATM-2 | CR-2.1 CR-3.1 CR-4.1 | ",
            ],
        ),
        (
            at("t1", "a.md"),
            (2, 2),
            &["2 t1:a.md:2 ATM-1 | t1 ATM-1, base ?base | CR-1.1 CR-3.1 | one, two earlier by t1"],
        ),
        (
            ShownFile::Working(path("b.md")),
            (4, 5),
            &[
                "4 t2:a.md:4 ATM-2 | t2 ATM-2 | CR-2.1 CR-3.1 CR-4.1 | ",
                "5 new - |  |  | typed",
            ],
        ),
    ];
    for (shown, (first, last), expected) in cases {
        let got: Vec<String> = annotate(shown, lines(*first, *last), &project.annotator())
            .unwrap()
            .iter()
            .map(row)
            .collect();
        assert_eq!(got, *expected, "{shown:?} {first}-{last}");
    }
}

#[test]
fn a_line_is_one_tasks_by_the_record_before_its_commits_message() {
    let mut project = Project::new();
    project
        .owners
        .record(commit("base"), atm_common::TaskKey::parse("ATM-7").unwrap());
    let got = annotate(&at("mv", "b.md"), lines(3, 3), &project.annotator()).unwrap();
    assert_eq!(row(&got[0]), "3 base:a.md:3 ATM-7 | base ATM-7 |  | ");
}

#[test]
fn lines_the_file_hasnt_are_refused() {
    let project = Project::new();
    let refused = annotate(&at("mv", "b.md"), lines(4, 6), &project.annotator()).unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("lines 4 to 6 aren't in b.md: it has 4 lines"),
        "{refused}"
    );
    assert!(annotate(&at("mv", "gone.md"), lines(1, 1), &project.annotator()).is_err());
}

#[test]
fn a_file_is_annotated_at_a_glance_from_one_blame_with_the_chains_on_the_whole_file() {
    let project = Project::new();
    let cases: &[(ShownFile, &[&str], &[&str])] = &[
        (
            at("mv", "b.md"),
            &[
                "1 base:a.md:1 ?base |  | top",
                "2 t2:a.md:2 ATM-2 | CR-2.1 CR-3.1 CR-4.1 | now",
                "3 base:a.md:3 ?base |  | ",
                "4 t2:a.md:4 ATM-2 | CR-2.1 CR-3.1 CR-4.1 | ",
            ],
            &["file"],
        ),
        (
            ShownFile::Working(path("b.md")),
            &[
                "1 base:a.md:1 ?base |  | top",
                "2 t2:a.md:2 ATM-2 | CR-2.1 CR-3.1 CR-4.1 | now",
                "3 base:a.md:3 ?base |  | ",
                "4 t2:a.md:4 ATM-2 | CR-2.1 CR-3.1 CR-4.1 | ",
                "5 new - |  | typed",
            ],
            &["file"],
        ),
        (
            at("t1", "a.md"),
            &[
                "1 base:a.md:1 ?base |  | top",
                "2 t1:a.md:2 ATM-1 | CR-1.1 CR-3.1 | one",
                "3 base:a.md:3 ?base |  | ",
            ],
            &[],
        ),
    ];
    for (shown, expected, file_chains) in cases {
        let got = annotate_file(shown, &project.annotator()).unwrap();
        let rows: Vec<String> = got.lines.iter().map(summary_row).collect();
        assert_eq!(rows, *expected, "{shown:?}");
        let on_file: Vec<&str> = got.file_chains.iter().map(|c| c.chain.0.as_str()).collect();
        assert_eq!(on_file, *file_chains, "{shown:?}");
    }
}

#[test]
fn a_chain_on_an_earlier_version_is_written_with_the_commit_that_changed_the_line() {
    let earlier = LineChain {
        chain: chain("one"),
        version: LineVersion::Earlier {
            changed_by: commit("t2"),
        },
    };
    let json = serde_json::to_value(&earlier).unwrap();
    assert_eq!(json["version"]["kind"], "earlier");
    assert_eq!(json["version"]["changed_by"], id("t2").to_string());
    let current = serde_json::to_value(LineVersion::Current).unwrap();
    assert_eq!(current, serde_json::json!({"kind": "current"}));
}

fn mock(origins: Vec<Option<LineOrigin>>) -> MockVersionControl {
    let mut vcs = MockVersionControl::new();
    let committed: Vec<LineOrigin> = origins.iter().flatten().cloned().collect();
    vcs.expect_line_origins()
        .returning(move |_, _| Ok(committed.clone()));
    vcs.expect_working_line_origins()
        .returning(move |_| Ok(origins.clone()));
    vcs.expect_message()
        .returning(|_| Err(Error::failed("no message")));
    vcs
}

#[test]
fn what_version_control_cant_tell_is_refused() {
    let (owners, reviews) = (CommitOwners::default(), ReviewIndex::default());
    let chains = chains();
    let annotator = |vcs| Annotator {
        vcs,
        owners: &owners,
        reviews: &reviews,
        chains: &chains,
    };

    let mut blame = MockVersionControl::new();
    blame
        .expect_line_origins()
        .returning(|_, _| Err(Error::failed("git blame failed")));
    blame
        .expect_working_line_origins()
        .returning(|_| Err(Error::failed("git blame failed")));
    for shown in [at("mv", "b.md"), ShownFile::Working(path("b.md"))] {
        let refused = annotate(&shown, lines(1, 1), &annotator(&blame)).unwrap_err();
        assert!(
            refused.to_string().contains("git blame failed"),
            "{refused}"
        );
        let refused = annotate_file(&shown, &annotator(&blame)).unwrap_err();
        assert!(
            refused.to_string().contains("git blame failed"),
            "{refused}"
        );
    }

    let mut log = mock(vec![Some(origin("t2", "a.md", 2))]);
    log.expect_line_history()
        .returning(|_, _, _, _| Err(Error::failed("git log -L failed")));
    let refused = annotate(&at("mv", "b.md"), lines(1, 1), &annotator(&log)).unwrap_err();
    assert!(
        refused.to_string().contains("git log -L failed"),
        "{refused}"
    );

    let zero = mock(vec![Some(origin("t2", "a.md", 0))]);
    let refused = annotate(&at("mv", "b.md"), lines(1, 1), &annotator(&zero)).unwrap_err();
    assert!(refused.to_string().contains("line 0"), "{refused}");

    let mut placing = mock(vec![Some(origin("t2", "a.md", 2))]);
    placing.expect_line_history().returning(|_, _, _, _| {
        Ok(vec![
            LineStep {
                commit: id("t2"),
                before: Some(atm_vcs::ParentLines {
                    commit: id("t1"),
                    path: path("a.md"),
                    lines: lines(2, 2),
                }),
            },
            LineStep {
                commit: id("t1"),
                before: None,
            },
        ])
    });
    placing
        .expect_resolve()
        .returning(|rev| atm_common::ObjectId::parse(rev.as_str()).ok());
    placing
        .expect_is_ancestor()
        .returning(|_, _| Err(Error::failed("git merge-base failed")));
    let refused = annotate(&at("mv", "b.md"), lines(1, 1), &annotator(&placing)).unwrap_err();
    assert!(refused.to_string().contains("merge-base"), "{refused}");
}
