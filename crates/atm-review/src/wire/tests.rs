//! The model as atm serves it: a review's header, rounds and chains in the shapes the REST routes keep, each kind of
//! round, anchor and comment a case; drafts never served; a stored change's files read from its patch.

use atm_common::review::{ChainId, CommentId, Patch, ReviewId, ReviewRef, Status, Takeover};
use atm_common::{Actor, Instant, ProjectPath, TaskHandle};
use atm_vcs::fake::id;
use atm_vcs::{LineNumber, LineOrigin};

use super::*;
use crate::code_review::{
    ChainPlace, CodeReview, CommentContent, CommitCodeVersion, CommitId, FileVersion, LivePosition,
    LiveReview, Markdown, Resolution, ReviewData, ReviewIdentity, ReviewTitle, RoundContent,
    RoundNumber, Snippet,
};

fn at(minute: u32) -> Instant {
    Instant::parse(&format!("2026-12-01T10:{minute:02}:00Z")).unwrap()
}

fn ann() -> Actor {
    Actor::named("Ann")
}

fn path(p: &str) -> ProjectPath {
    ProjectPath::parse(p).unwrap()
}

fn data(status: Status) -> ReviewData {
    ReviewData {
        title: ReviewTitle::new("The change"),
        summary: Markdown::new("What to check"),
        status,
        author: Some(Actor::named("claude:1")),
        worker: Some(Takeover {
            by: Actor::named("claude:2"),
            from: None,
            at: at(30),
        }),
        reviewers: vec![ann()],
        created: at(0),
        updated: at(40),
    }
}

fn comment(id: &str, minute: u32) -> Comment {
    Comment {
        content: CommentContent {
            id: CommentId(id.into()),
            kind: CommentKind::Remark,
            author: ann(),
            body: Markdown::new(format!("{id} says")),
            state: CommentState::Published,
        },
        at: at(minute),
    }
}

/// `comment`, of `kind` and in `state`
fn shaped(mut comment: Comment, kind: CommentKind, state: CommentState) -> Comment {
    comment.content.kind = kind;
    comment.content.state = state;
    comment
}

fn chain(id: &str, anchor: Anchor, made_in: u32, first: Comment) -> Chain {
    Chain {
        id: ChainId(id.into()),
        place: ChainPlace {
            anchor,
            made_in: RoundNumber::new(made_in).unwrap(),
            snippet: None,
        },
        first,
        replies: Vec::new(),
        resolution: None,
    }
}

/// CR-7
fn identity() -> ReviewIdentity {
    ReviewIdentity::numbered(ReviewId("0193a1b2-0000-7000-8000-00000000abcd".into()), 7)
}

fn round(number: u32, version: Box<dyn CodeVersion>, note: &str) -> Round {
    Round {
        content: RoundContent {
            number: RoundNumber::new(number).unwrap(),
            version,
            note: Markdown::new(note),
            by: Actor::named("claude:1"),
        },
        at: at(number),
    }
}

const CHANGE: &str = "diff --git a/new.rs b/new.rs\nnew file mode 100644\n--- /dev/null\n+++ b/new.rs\n@@ -0,0 +1 @@\n+new\n";

fn code_review() -> CodeReview {
    let mut code = CodeReview::starting_at(
        identity(),
        data(Status::ChangesRequested),
        vec![TaskHandle::parse("ATM-1").unwrap()],
        Box::new(CommitCodeVersion {
            commit: CommitId::new(id("base")),
        }),
    );
    code.references = vec![TaskHandle::parse("ATM-9").unwrap()];
    code.submodule = Some(path("lib"));
    code.restore_round(round(
        1,
        Box::new(CommitCodeVersion {
            commit: CommitId::new(id("a")),
        }),
        "First",
    ))
    .unwrap();
    code.restore_round(round(
        2,
        Box::new(DiffCodeVersion {
            base: Some(CommitId::new(id("a"))),
            patch: Patch(CHANGE.into()),
        }),
        "",
    ))
    .unwrap();
    code.restore_round(round(
        3,
        Box::new(DiffCodeVersion {
            base: None,
            patch: Patch(CHANGE.into()),
        }),
        "",
    ))
    .unwrap();
    code
}

#[test]
fn a_code_reviews_header_and_rounds_are_served_as_they_were() {
    let mut model = ReviewModel::Code(code_review());
    model.refer_to_as(ReviewRef("CR-7.1".into()));
    let served = review(&model);
    let header = &served.header;
    assert_eq!(header.reference.0, "CR-7.1", "the store's reference");
    assert_eq!((header.number, header.title.as_str()), (7, "The change"));
    assert_eq!(header.status, Status::ChangesRequested);
    assert_eq!(
        header.tasks,
        [TaskHandle::parse("ATM-1").unwrap()],
        "the tasks it covers"
    );
    assert_eq!(header.author, Some(Actor::named("claude:1")));
    assert_eq!(header.worker.as_ref().unwrap().by, Actor::named("claude:2"));
    assert_eq!(header.baseline, Some(id("base")));
    assert_eq!((header.created, header.updated), (at(0), at(40)));
    assert_eq!(served.summary, "What to check");
    let kinds: Vec<&RoundKind> = served.rounds.iter().map(|r| &r.kind).collect();
    assert_eq!(
        kinds,
        [
            &RoundKind::Commit {
                commit: id("a").to_string(),
                version: COMMIT_ROUND_FORMAT
            },
            &RoundKind::Working {
                base: id("a").to_string()
            },
            &RoundKind::Files,
        ]
    );
    let first = &served.rounds[0];
    assert_eq!(first.files, [], "a commit round's files are derived");
    assert_eq!(
        (first.note.as_deref(), first.submodule.as_deref()),
        (Some("First"), Some("lib"))
    );
    assert_eq!(
        (first.number, &first.by, first.at),
        (1, &Actor::named("claude:1"), at(1))
    );
    assert_eq!(served.rounds[1].note, None, "no note");
    assert_eq!(
        served.rounds[1].files,
        [FileChange {
            path: "new.rs".into(),
            status: FileStatus::Added,
            binary: false
        }]
    );
}

/// The code review with a chain of each anchor: t1 on a line (resolved, a reply and a draft reply), t2 live, t3 a whole
/// file, t4 a poke, t5 begun by a draft
fn with_every_chain() -> CodeReview {
    let mut code = code_review();
    let mut on_line = chain(
        "t1",
        Anchor::Line(LineOrigin {
            commit: id("a"),
            path: path("f.rs"),
            line: LineNumber(4),
        }),
        1,
        comment("c1", 10),
    );
    on_line.place.snippet = Some(Snippet::new("four\nfive"));
    on_line.replies = vec![
        comment("c2", 11),
        shaped(comment("c3", 12), CommentKind::Remark, CommentState::Draft),
    ];
    on_line.resolution = Some(Resolution {
        by: ann(),
        at: at(13),
    });
    let live = chain(
        "t2",
        Anchor::Live(LivePosition {
            path: path("w.rs"),
            line: LineNumber(2),
            content: "two".into(),
        }),
        2,
        comment("c4", 14),
    );
    let file = chain(
        "t3",
        Anchor::File(FileVersion {
            commit: CommitId::new(id("a")),
            path: path("doc.md"),
        }),
        1,
        comment("c5", 15),
    );
    let poke = chain(
        "t4",
        Anchor::Review,
        3,
        shaped(
            comment("c6", 16),
            CommentKind::Poke,
            CommentState::Published,
        ),
    );
    let drafted = chain(
        "t5",
        Anchor::Review,
        3,
        shaped(comment("c7", 17), CommentKind::Remark, CommentState::Draft),
    );
    for c in [on_line, live, file, poke, drafted] {
        code.add_chain(c).unwrap();
    }
    code
}

/// Each anchor where it points, each comment as it was: a resolved chain, an open one, a poke; replies under the first,
/// drafts its author's alone
#[test]
fn chains_are_served_with_their_first_comment_and_replies_drafts_left_out() {
    let served = review(&ReviewModel::Code(with_every_chain()));
    let ids: Vec<&str> = served.chains.iter().map(|c| c.id.0.as_str()).collect();
    assert_eq!(
        ids,
        ["t1", "t2", "t3", "t4"],
        "one begun by a draft isn't served"
    );
    let first = &served.chains[0];
    assert_eq!(
        first.anchor,
        WireAnchor {
            round: Some(1),
            path: Some("f.rs".into()),
            side: Side::New,
            lines: Some((4, 5)),
            quote: Some("four\nfive".into()),
            origin: Some(BlameOrigin {
                commit: id("a"),
                path: path("f.rs"),
                line: std::num::NonZeroU32::new(4).unwrap(),
            }),
        }
    );
    let [top] = first.comments.as_slice() else {
        panic!("one first comment");
    };
    assert_eq!(
        (top.id.0.as_str(), top.body.as_str(), top.resolved, top.poke),
        ("c1", "c1 says", Some(true), false)
    );
    let replies: Vec<(&str, Option<bool>)> = top
        .replies
        .iter()
        .map(|r| (r.id.0.as_str(), r.resolved))
        .collect();
    assert_eq!(replies, [("c2", None)], "the draft reply isn't served");
    let live = &served.chains[1];
    assert_eq!(
        (
            live.anchor.round,
            live.anchor.path.as_deref(),
            live.anchor.lines,
            live.anchor.quote.as_deref(),
            &live.anchor.origin
        ),
        (Some(2), Some("w.rs"), Some((2, 2)), Some("two"), &None)
    );
    assert_eq!(live.comments[0].resolved, Some(false), "open");
    let file = &served.chains[2];
    assert_eq!(
        (
            file.anchor.path.as_deref(),
            file.anchor.lines,
            file.anchor.quote.as_deref()
        ),
        (Some("doc.md"), None, None)
    );
    let poke = &served.chains[3];
    assert_eq!(
        (poke.anchor.round, poke.anchor.path.as_deref()),
        (Some(3), None)
    );
    assert_eq!(
        (poke.comments[0].poke, poke.comments[0].resolved),
        (true, None),
        "a poke has no box"
    );
}

#[test]
fn a_live_review_has_no_rounds_and_its_chains_were_made_on_none() {
    let live = LiveReview {
        identity: identity(),
        data: data(Status::Live),
        baseline: CommitId::new(id("b")),
        chains: vec![chain("t1", Anchor::Review, 1, comment("c1", 10))],
    };
    let served = review(&ReviewModel::Live(live));
    assert_eq!(served.rounds, []);
    assert_eq!(served.header.baseline, Some(id("b")));
    assert_eq!(served.header.tasks, []);
    assert_eq!(served.chains[0].anchor.round, None);
}

#[test]
fn a_patchs_files_are_its_sections_each_as_it_changed() {
    let patch = "\
diff --git a/added.rs b/added.rs
new file mode 100644
--- /dev/null
+++ b/added.rs
@@ -0,0 +1 @@
+x
diff --git a/gone.rs b/gone.rs
deleted file mode 100644
--- a/gone.rs
+++ /dev/null
diff --git a/old name.rs b/new name.rs
similarity index 90%
rename from old name.rs
rename to new name.rs
diff --git a/f.rs b/f.rs
--- a/f.rs
+++ b/f.rs
@@ -1 +1 @@
-a
+b
diff --git a/logo.png b/logo.png
Binary files a/logo.png and b/logo.png differ
diff --git a/shot.png b/shot.png
new file mode 100644
index 0000000000000000000000000000000000000000..d00491fd7e5bb6fa28c517a0bb32b8b506539d4d
GIT binary patch
literal 2
JcmZQ#00031

literal 0
HcmV?d00001

";
    let file = |path: &str, status: FileStatus, binary: bool| FileChange {
        path: path.into(),
        status,
        binary,
    };
    assert_eq!(
        files_of(patch),
        [
            file("added.rs", FileStatus::Added, false),
            file("gone.rs", FileStatus::Deleted, false),
            file(
                "new name.rs",
                FileStatus::Renamed {
                    from: "old name.rs".into()
                },
                false
            ),
            file("f.rs", FileStatus::Modified, false),
            file("logo.png", FileStatus::Modified, true),
            // Its bytes in the patch: rebuilt from it, not left out
            file("shot.png", FileStatus::Added, false),
        ]
    );
    assert_eq!(files_of(""), []);
    assert_eq!(files_of("not a patch\n+++ b/x\n"), []);
}
