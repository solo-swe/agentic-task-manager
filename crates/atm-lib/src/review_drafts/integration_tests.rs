// A reviewer's drafts (ATM-612, ATM-1175), on a project in git with a review in its folder: what a draft takes and
// refuses, where it is kept and for whom, and publishing them with a decision (each kind) or on their own.

use std::path::Path;

use serde_json::json;

use atm_common::review_draft::Place;

use super::{DraftUpdate, NewDraft};
use crate::project::Project;
use crate::review_requests::{Decision, DecisionKind, submit_decision};
use crate::reviews::{
    self, Anchor, CommentId, NewReview, NewRound, Patch, ReviewRef, Reviews, RoundKind, Side,
    Status,
};

struct Dir(std::path::PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn dir() -> Dir {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let count = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("atm-lib-drafts-{}-{count}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    // Without Windows' `\\?\` prefix, as atm and git name the folder
    Dir(atm_common::pathtext::canonical(&path).unwrap())
}

fn round() -> NewRound {
    NewRound {
        // A change stored on its base, a full ID as atm records it (ATM-659): a commit round's commit would have to be
        // one the repository has, to be kept (ADR-018 §7)
        kind: RoundKind::Working {
            base: "a".repeat(40),
        },
        submodule: None,
        // The file the drafts are on: a comment is on one of its round's files (ATM-658), read from its change
        files: vec![atm_review::model::FileChange {
            path: "src/a.rs".into(),
            status: reviews::FileStatus::Modified,
            binary: false,
        }],
        patch: Patch("diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n".into()),
        by: "claude:1".into(),
        note: None,
    }
}

/// A project in git (in `root/repo`) with T-1 in progress and CR-1 on it, `status`, by an agent, reviewed by Hakan.
struct Setup {
    _dir: Dir,
    repo: std::path::PathBuf,
}

fn setup(status: Status) -> Setup {
    let dir = dir();
    let repo = dir.0.join("repo");
    std::fs::create_dir_all(repo.join(".agentic-task-manager")).unwrap();
    assert!(
        atm_db::git::Git::system()
            .ask(&["init", "-q"], &repo)
            .is_some()
    );
    let tasks = json!({
        "meta": { "project": "Drafts", "review": "blocker" },
        "tasks": [{ "id": "T-1", "name": "One", "type": "feature", "status": "in_progress", "started_by": "claude:1" }]
    });
    std::fs::write(
        repo.join(".agentic-task-manager/tasks.json"),
        tasks.to_string(),
    )
    .unwrap();
    let mut agent = open(&repo, "claude:1");
    reviews::create(
        &mut agent,
        NewReview {
            title: "One".into(),
            summary: String::new(),
            tasks: vec![atm_common::TaskHandle::parse("T-1").unwrap()],
            author: Some("claude:1".into()),
            reviewers: vec!["Hakan".into()],
            baseline: None,
            status: if status == Status::Draft {
                Status::Draft
            } else {
                Status::Waiting
            },
            first: round(),
        },
    )
    .unwrap();
    if !matches!(status, Status::Draft | Status::Waiting) {
        crate::reviews::test_support::set_status(&agent, &cr(), status);
    }
    Setup { _dir: dir, repo }
}

/// The project in `root`, opened in an atm of memory parts on the machine's git, as `actor`
fn open(root: &Path, actor: &str) -> Project {
    crate::runtime::MemoryRuntime::default()
        .runtime()
        .with_git(atm_db::git::Git::system())
        .open_project(&atm_common::ProjectAddress::of_folder(root), false)
        .unwrap()
        .with_actor(Some(actor.into()))
}
fn cr() -> ReviewRef {
    ReviewRef("CR-1".into())
}
fn on_lines(body: &str) -> NewDraft {
    NewDraft {
        path: Some("src/a.rs".into()),
        lines: Some((3, 4)),
        // Its two lines: a chain spans as many lines as it quotes (ADR-018)
        quote: Some("let a = 1;\nlet b = 2;".into()),
        body: body.into(),
        ..NewDraft::default()
    }
}
fn reply(to: &str, body: &str) -> NewDraft {
    NewDraft {
        reply_to: Some(CommentId(to.to_string())),
        body: body.into(),
        ..NewDraft::default()
    }
}
/// A comment made on CR-1 now, by `by`: its ID.
fn comment(s: &Setup, by: &str) -> CommentId {
    let project = open(&s.repo, by);
    let mut store = reviews::store(&project).unwrap();
    Reviews::new(&mut store)
        .comment(
            &cr(),
            &Anchor {
                round: Some(1),
                ..Anchor::default()
            },
            "Why?",
            &by.into(),
        )
        .unwrap()
        .comment
}
fn review(s: &Setup) -> reviews::Review {
    reviews::read(&open(&s.repo, "Hakan"), &cr()).unwrap()
}
fn decide(s: &Setup, decision: DecisionKind, body: Option<&str>) -> atm_common::Result<Status> {
    submit_decision(
        &mut open(&s.repo, "Hakan"),
        &cr(),
        &Decision {
            decision,
            body: body.map(String::from),
            override_rules: None,
        },
    )
    .map(|h| h.status)
}

#[test]
fn a_draft_is_a_comment_in_the_reviews_folder_shown_to_its_author_alone() {
    let s = setup(Status::Waiting);
    let hakan = open(&s.repo, "Hakan");
    let c1 = comment(&s, "claude:1");
    let first = super::add_draft(&hakan, &cr(), on_lines("Rename this.")).unwrap();
    let second = super::add_draft(&hakan, &cr(), reply(&c1.0, "Because.")).unwrap();
    assert_eq!((first.id.0.as_str(), second.id.0.as_str()), ("c2", "c3"));
    // Anchored on the round it was written on, the latest when none is named
    assert_eq!(
        first.place,
        Place::Comment {
            path: Some("src/a.rs".into()),
            lines: Some((3, 4)),
            side: Side::New,
            quote: Some("let a = 1;\nlet b = 2;".into()),
            round: Some(1),
        }
    );
    assert_eq!(second.place, Place::Reply { to: c1.clone() });
    let listed = super::list_drafts(&hakan, &cr()).unwrap();
    assert_eq!(listed, vec![second, first], "c1's chain first");
    // Not served: the review shows its one published comment
    assert_eq!(review(&s).comments().count(), 1);
    // Kept in the review's comments, marked as drafts
    let folder = s.repo.join(".agentic-task-manager/reviews");
    let kept: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .flatten()
        .filter_map(|review| std::fs::read_to_string(review.path().join("comments.md")).ok())
        .collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].matches("[draft]").count(), 2, "{}", kept[0]);
}

/// ATM-674, audit R11: drafts added at once (two tabs, the dashboard and a terminal) are all kept, each its own number
#[test]
fn drafts_added_at_once_are_all_kept() {
    let s = setup(Status::Waiting);
    std::thread::scope(|scope| {
        for n in 0..8 {
            let repo = &s.repo;
            scope.spawn(move || {
                let hakan = open(repo, "Hakan");
                super::add_draft(&hakan, &cr(), on_lines(&format!("Draft {n}."))).unwrap();
            });
        }
    });
    let listed = super::list_drafts(&open(&s.repo, "Hakan"), &cr()).unwrap();
    let mut ids: Vec<&str> = listed.iter().map(|d| d.id.0.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!((listed.len(), ids.len()), (8, 8), "{listed:?}");
}

#[test]
fn drafts_are_one_persons_and_never_an_agents() {
    let s = setup(Status::Waiting);
    super::add_draft(&open(&s.repo, "Hakan"), &cr(), on_lines("Mine.")).unwrap();
    // Another person on the same review sees none of them
    assert_eq!(
        super::list_drafts(&open(&s.repo, "Ana"), &cr())
            .unwrap()
            .len(),
        0
    );
    // An agent drafts nothing, and reads none
    let agent = open(&s.repo, "claude:1");
    for result in [
        super::add_draft(&agent, &cr(), on_lines("x")).map(|_| ()),
        super::list_drafts(&agent, &cr()).map(|_| ()),
    ] {
        assert_eq!(
            result.unwrap_err().to_string(),
            "a person drafts a review's comments: an agent comments at once (atm review comment)"
        );
    }
}

#[test]
fn a_draft_refuses_what_a_comment_would_and_a_reply_with_a_place_of_its_own() {
    let s = setup(Status::Waiting);
    let hakan = open(&s.repo, "Hakan");
    let add = |new: NewDraft| {
        super::add_draft(&hakan, &cr(), new)
            .unwrap_err()
            .to_string()
    };
    assert_eq!(add(on_lines("  ")), "the draft is empty");
    assert_eq!(
        add(NewDraft {
            round: Some(2),
            ..on_lines("x")
        }),
        "CR-1 has no round 2"
    );
    assert_eq!(add(reply("c9", "x")), "no comment c9");
    assert_eq!(
        add(NewDraft {
            reply_to: Some(atm_common::review::CommentId("c1".to_string())),
            ..on_lines("x")
        }),
        "a reply is placed by the comment it answers: give no file, lines, quote or round"
    );
    assert!(super::add_draft(&hakan, &ReviewRef("CR-9".into()), on_lines("x")).is_err());
    // Nothing kept from any of them
    assert_eq!(super::list_drafts(&hakan, &cr()).unwrap().len(), 0);
    // An ended review takes drafts, as it takes comments (ATM-1111), and sends them
    for ended in [Status::Approved, Status::Closed] {
        let s = setup(ended);
        let hakan = open(&s.repo, "Hakan");
        super::add_draft(&hakan, &cr(), on_lines("Later.")).unwrap();
        assert_eq!(
            super::send_drafts(&hakan, &cr()).unwrap().len(),
            1,
            "{ended:?}"
        );
        assert_eq!(review(&s).header.status, ended);
    }
}

/// ATM-1123: a draft on a live review is on no round, anchored to its line of the working copy as a comment made then
/// would be: by the line's text, the line not committed
#[test]
fn a_live_review_drafts_what_is_there_now() {
    let s = setup(Status::Waiting);
    let git = |args: &[&str]| {
        assert!(
            atm_db::git::Git::system().ask(args, &s.repo).is_some(),
            "{args:?}"
        );
    };
    std::fs::create_dir_all(s.repo.join("src")).unwrap();
    std::fs::write(s.repo.join("src/a.rs"), "one\n").unwrap();
    git(&["add", "src/a.rs"]);
    git(&[
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@t",
        "commit",
        "-q",
        "-m",
        "base",
    ]);
    std::fs::write(s.repo.join("src/a.rs"), "one\ntwo\n").unwrap();
    let mut hakan = open(&s.repo, "Hakan");
    let opening = crate::review_requests::ReviewOpening {
        title: "As it is".into(),
        summary: String::new(),
        tasks: Vec::new(),
        reviewers: Vec::new(),
        start: crate::review_requests::ReviewStart::Live,
        change: crate::review_requests::ChangeToReview::default(),
    };
    let live = crate::review_requests::open_review(&mut hakan, opening).unwrap();
    let on_two = NewDraft {
        path: Some("src/a.rs".into()),
        lines: Some((2, 2)),
        quote: Some("two".into()),
        ..on_lines("Why two?")
    };
    let draft = super::add_draft(&hakan, &live.reference, on_two).unwrap();
    assert!(matches!(draft.place, Place::Comment { round: None, .. }));
    assert_eq!(
        super::send_drafts(&hakan, &live.reference).unwrap().len(),
        1
    );
    let sent = reviews::read(&hakan, &live.reference).unwrap();
    let anchor = &sent.chains[0].anchor;
    assert_eq!(
        (anchor.round, anchor.origin.is_none(), anchor.lines),
        (None, true, Some((2, 2)))
    );
    assert!(sent.rounds.is_empty(), "sending stores no round");
}

#[test]
fn a_draft_is_edited_and_removed() {
    let s = setup(Status::Waiting);
    let hakan = open(&s.repo, "Hakan");
    let d1 = super::add_draft(&hakan, &cr(), on_lines("One.")).unwrap();
    let edit = |id: &CommentId, body: &str| {
        super::update_draft(&hakan, &cr(), id, &DraftUpdate { body: body.into() })
    };
    assert_eq!(edit(&d1.id, "One, better.").unwrap().body, "One, better.");
    assert_eq!(
        edit(&d1.id, " ").unwrap_err().to_string(),
        "the draft is empty"
    );
    assert_eq!(
        edit(&CommentId("c7".into()), "x").unwrap_err().to_string(),
        "you have no draft c7 on CR-1"
    );
    super::remove_draft(&hakan, &cr(), &d1.id).unwrap();
    assert_eq!(
        super::remove_draft(&hakan, &cr(), &d1.id)
            .unwrap_err()
            .to_string(),
        "you have no draft c1 on CR-1"
    );
    assert_eq!(super::list_drafts(&hakan, &cr()).unwrap().len(), 0);
}

#[test]
fn drafts_are_sent_with_each_decision_in_order_and_are_gone_after() {
    for (decision, body, status) in [
        (
            DecisionKind::RequestChanges,
            Some("Two things."),
            Status::ChangesRequested,
        ),
        (
            DecisionKind::Comment,
            Some("Some thoughts."),
            Status::Waiting,
        ),
        // No words of its own: only the drafts sent (Publish comments)
        (DecisionKind::Comment, None, Status::Waiting),
    ] {
        let s = setup(Status::Waiting);
        let hakan = open(&s.repo, "Hakan");
        let c1 = comment(&s, "claude:1");
        super::add_draft(&hakan, &cr(), on_lines("Rename this.")).unwrap();
        super::add_draft(&hakan, &cr(), reply(&c1.0, "Because.")).unwrap();
        assert_eq!(decide(&s, decision, body).unwrap(), status, "{decision:?}");
        let after = review(&s);
        let bodies: Vec<&str> = after.comments().map(|c| c.body.as_str()).collect();
        let mut expected = vec!["Why?", "Because.", "Rename this."];
        expected.extend(body);
        let mut sorted = bodies.clone();
        sorted.sort_unstable();
        expected.sort_unstable();
        assert_eq!(sorted, expected, "{decision:?}");
        // Sent as the user, the drafted comment on its file's lines
        let drafted = after.comments().find(|c| c.body == "Rename this.").unwrap();
        assert_eq!(drafted.author, "Hakan");
        let chain = after
            .chains
            .iter()
            .find(|ch| ch.comments.iter().any(|c| c.body == "Rename this."))
            .unwrap();
        assert_eq!(
            (chain.anchor.path.as_deref(), chain.anchor.lines),
            (Some("src/a.rs"), Some((3, 4)))
        );
        assert_eq!(super::list_drafts(&hakan, &cr()).unwrap().len(), 0);
    }
}

/// ATM-1135: an approval with a drafted comment, which would be open, is refused before any draft is sent
#[test]
fn an_approval_with_drafts_that_would_be_open_is_refused_before_any_is_sent() {
    let s = setup(Status::Waiting);
    let hakan = open(&s.repo, "Hakan");
    super::add_draft(&hakan, &cr(), on_lines("Rename this.")).unwrap();
    assert_eq!(
        decide(&s, DecisionKind::Approve, None)
            .unwrap_err()
            .to_string(),
        "CR-1 can't be approved while comments are open: c1 (your draft)"
    );
    assert_eq!(review(&s).comments().count(), 0);
    assert_eq!(super::list_drafts(&hakan, &cr()).unwrap().len(), 1);
    // A reply drafted doesn't stand in the way: sent, then approved
    let s = setup(Status::Waiting);
    let c1 = comment(&s, "claude:1");
    let project = open(&s.repo, "Hakan");
    let mut store = reviews::store(&project).unwrap();
    Reviews::new(&mut store)
        .resolve(&cr(), &c1, true, &"Hakan".into())
        .unwrap();
    super::add_draft(&project, &cr(), reply(&c1.0, "Thanks.")).unwrap();
    assert_eq!(
        decide(&s, DecisionKind::Approve, None).unwrap(),
        Status::Approved
    );
    assert!(review(&s).comments().any(|c| c.body == "Thanks."));
}

#[test]
fn a_decision_refused_sends_no_draft_and_a_comment_needs_words_or_drafts() {
    // Sent back already: not sent back again, and the drafts stay
    let s = setup(Status::ChangesRequested);
    super::add_draft(&open(&s.repo, "Hakan"), &cr(), on_lines("x")).unwrap();
    assert!(decide(&s, DecisionKind::RequestChanges, Some("Again.")).is_err());
    assert_eq!(review(&s).comments().count(), 0);
    // There, Publish comments sends them and leaves it sent back
    assert_eq!(
        decide(&s, DecisionKind::Comment, None).unwrap(),
        Status::ChangesRequested
    );
    assert_eq!(review(&s).comments().count(), 1);
    // Nothing to say and nothing drafted
    assert_eq!(
        decide(&s, DecisionKind::Comment, None)
            .unwrap_err()
            .to_string(),
        "a comment on the review needs its text, or drafts to send"
    );
}
