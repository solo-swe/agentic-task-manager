//! What a page does to a review, on the in-memory stores: open one (a live one of the working copy), comment, poke,
//! reply, edit or resolve a comment, decide (with the person's drafts), close, reopen, name its tasks, and move a live
//! review's baseline.

use atm_vcs::Vcs;
use std::sync::Arc;

use super::super::{
    ChangeToReview, CommentUpdate, Decision, DecisionKind, FirstLiveComment, NewComment, NewPoke,
    NewReply, ReviewBaseline, ReviewClosing, ReviewOpening, ReviewReopening, ReviewStart,
    ReviewTasks, add_comment, close_review, open_review, poke_review, reopen_review,
    reply_to_comment, save_live_review, set_review_baseline, set_review_tasks, submit_decision,
    update_comment,
};
use super::repository;
use crate::project::Project;
use crate::review_drafts::{NewDraft, add_draft, list_drafts};
use crate::reviews::test_support::{
    AGENT, HAKAN, as_actor, has_review, in_progress, new_review, project, project_on, review, tasks,
};
use crate::reviews::{CommentId, ReviewRef, RoundKind, Side, Status, create};

fn cr1() -> ReviewRef {
    ReviewRef("CR-1".into())
}

/// T-1 and T-2, the agent's in progress, on the mock repository; CR-1 of T-1 open, by the agent; Hakan's turn
fn reviewed() -> Project {
    let mut p = project_on(
        &tasks(&[in_progress("T-1"), in_progress("T-2")]),
        AGENT,
        Vcs::new(Arc::new(repository())),
    );
    create(&mut p, new_review(&["T-1"], Status::Waiting, Some(AGENT))).unwrap();
    as_actor(p, HAKAN)
}

fn comment(body: &str, round: Option<u32>) -> NewComment {
    NewComment {
        path: None,
        lines: None,
        side: Side::New,
        quote: None,
        round,
        body: body.into(),
    }
}

fn decision(decision: DecisionKind, body: Option<&str>) -> Decision {
    Decision {
        decision,
        body: body.map(String::from),
        override_rules: None,
    }
}

#[test]
fn a_page_opens_a_review_of_the_change_it_names_as_the_project_s_actor() {
    let mut agent = as_actor(reviewed(), AGENT);
    let opening = ReviewOpening {
        title: "Changes".into(),
        summary: "Read these.".into(),
        tasks: vec!["T-2".into()],
        reviewers: vec![HAKAN.into()],
        start: ReviewStart::Open,
        change: ChangeToReview {
            uncommitted: true,
            ..ChangeToReview::default()
        },
    };
    let header = open_review(&mut agent, opening).unwrap();
    assert_eq!(
        (header.reference.0.as_str(), header.status),
        ("CR-2", Status::Waiting)
    );
    assert_eq!(header.author.unwrap(), AGENT);
    let opened = review(&agent, "CR-2");
    assert_eq!(opened.summary.as_str(), "Read these.");
    assert!(matches!(opened.rounds[0].kind, RoundKind::Working { .. }));
    // A draft
    let opening = ReviewOpening {
        title: "T".into(),
        summary: String::new(),
        tasks: Vec::new(),
        reviewers: Vec::new(),
        start: ReviewStart::Draft,
        change: ChangeToReview {
            uncommitted: true,
            ..ChangeToReview::default()
        },
    };
    assert_eq!(
        open_review(&mut agent, opening).unwrap().status,
        Status::Draft
    );
}

#[test]
fn a_comment_goes_on_the_round_named_else_the_latest() {
    let hakan = reviewed();
    let first = add_comment(&hakan, &cr1(), comment("On one.", None)).unwrap();
    assert_eq!(first, CommentId("c1".into()));
    assert_eq!(review(&hakan, "CR-1").chains[0].anchor.round, Some(1));
    add_comment(&hakan, &cr1(), comment("Also one.", Some(1))).unwrap();
    assert_eq!(review(&hakan, "CR-1").chains[1].anchor.round, Some(1));
    assert_eq!(
        add_comment(&hakan, &cr1(), comment(" ", None))
            .unwrap_err()
            .to_string(),
        "the comment is empty"
    );
    assert!(add_comment(&hakan, &ReviewRef("CR-9".into()), comment("x", None)).is_err());
}

/// ATM-1130: a comment on lines of a round ending at a commit keeps its first line's blame origin, the comment taken on
/// any file the commit has (not only the round's) and refused on one it hasn't
#[test]
fn a_comment_on_lines_keeps_its_first_lines_blame_origin() {
    use atm_vcs::fake::{FakeRepository, id};
    let mut repo = FakeRepository::default();
    repo.commit_on_head(
        "base",
        "base",
        &[("a.md", Some(b"1\n2\n")), ("u.md", Some(b"u\n"))],
    );
    repo.commit_on_head("c1", "c1", &[("a.md", Some(b"1\ntwo\n"))]);
    let mut agent = project_on(&tasks(&[in_progress("T-1")]), AGENT, repo.handle());
    let mut range = new_review(&["T-1"], Status::Waiting, Some(AGENT));
    range.first.kind = RoundKind::Range {
        base: id("base").to_string(),
        head: id("c1").to_string(),
    };
    create(&mut agent, range).unwrap();
    let hakan = as_actor(agent, HAKAN);
    let on = |path: &str, line: u32| NewComment {
        path: Some(path.into()),
        lines: Some((line, line)),
        ..comment("Here.", None)
    };
    add_comment(&hakan, &cr1(), on("a.md", 2)).unwrap();
    // A file no round changed, the commit has
    add_comment(&hakan, &cr1(), on("u.md", 1)).unwrap();
    let origins: Vec<String> = review(&hakan, "CR-1")
        .chains
        .iter()
        .map(|c| {
            let o = c.anchor.origin.as_ref().unwrap();
            let name = ["base", "c1"]
                .into_iter()
                .find(|n| id(n) == o.commit)
                .unwrap();
            format!("{name}:{}:{}", o.path, o.line)
        })
        .collect();
    assert_eq!(origins, ["c1:a.md:2", "base:u.md:1"]);
    let refused = add_comment(&hakan, &cr1(), on("gone.md", 1)).unwrap_err();
    assert!(
        refused.to_string().contains("gone.md isn't in"),
        "{refused}"
    );
    assert_eq!(review(&hakan, "CR-1").chains.len(), 2, "nothing added");
}

/// ATM-1123: a live review is opened at `HEAD` with no round; a comment on its working copy is made on no round (one its
/// page numbered too), anchored by its line's blame origin where the line is committed and by the line's text where it
/// isn't
#[test]
fn a_comment_on_a_live_review_is_anchored_to_its_line_in_the_working_copy() {
    use atm_vcs::fake::{FakeRepository, id};
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.md", Some(b"1\n2\n"))]);
    let file = repo.file("a.md");
    file.data = b"1\n2\nnew\n".to_vec();
    file.tracked = true;
    let mut hakan = project_on(&tasks(&[in_progress("T-1")]), HAKAN, repo.handle());
    let opening = ReviewOpening {
        title: "As it is".into(),
        summary: String::new(),
        tasks: Vec::new(),
        reviewers: Vec::new(),
        start: ReviewStart::Live,
        change: ChangeToReview::default(),
    };
    let header = open_review(&mut hakan, opening).unwrap();
    assert_eq!(
        (header.status, header.baseline.as_ref()),
        (Status::Live, Some(&id("base")))
    );
    assert!(
        review(&hakan, "CR-1").rounds.is_empty(),
        "opened with no round"
    );
    let on = |line: u32, round: Option<u32>| NewComment {
        path: Some("a.md".into()),
        lines: Some((line, line)),
        ..comment("Here.", round)
    };
    add_comment(&hakan, &cr1(), on(2, None)).unwrap();
    add_comment(&hakan, &cr1(), on(3, Some(1))).unwrap();
    let chains = review(&hakan, "CR-1").chains;
    let committed = &chains[0].anchor;
    assert_eq!(committed.round, None);
    let origin = committed.origin.as_ref().unwrap();
    assert_eq!(
        (&origin.commit, origin.path.as_str(), origin.line.get()),
        (&id("base"), "a.md", 2)
    );
    let live = &chains[1].anchor;
    assert_eq!(
        (live.round, live.origin.is_none(), live.lines),
        (None, true, Some((3, 3)))
    );
    assert!(
        live.quote.as_deref().unwrap().starts_with("new"),
        "{live:?}"
    );
}

/// ATM-1123: a live review names no task, and its baseline is a commit here; a refusal opens nothing
#[test]
fn a_live_review_naming_a_task_or_a_base_that_isnt_a_commit_is_refused() {
    use atm_vcs::fake::FakeRepository;
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.md", Some(b"1\n"))]);
    let mut hakan = project_on(&tasks(&[in_progress("T-1")]), HAKAN, repo.handle());
    let opening = |tasks: Vec<String>, base: Option<&str>| ReviewOpening {
        title: "As it is".into(),
        summary: String::new(),
        tasks,
        reviewers: Vec::new(),
        start: ReviewStart::Live,
        change: ChangeToReview {
            base: base.map(Into::into),
            ..ChangeToReview::default()
        },
    };
    let named = open_review(&mut hakan, opening(vec!["T-1".into()], None)).unwrap_err();
    assert!(named.to_string().contains("names no task"), "{named}");
    let gone = open_review(&mut hakan, opening(Vec::new(), Some("nowhere"))).unwrap_err();
    assert!(gone.to_string().contains("isn't a commit here"), "{gone}");
    assert!(!has_review(&hakan, "CR-1"));
}

/// ATM-628: an unsaved live view's first comment saves it as a live review, titled Live review, against the base the
/// view had (HEAD when none), and is its first chain, anchored as a live review's comment is
#[test]
fn an_unsaved_live_views_first_comment_saves_it_as_a_live_review() {
    use atm_vcs::fake::{FakeRepository, id};
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.md", Some(b"1\n2\n"))]);
    repo.commit_on_head("next", "next", &[("a.md", Some(b"1\n2\n3\n"))]);
    let file = repo.file("a.md");
    file.data = b"1\n2\n3\nnew\n".to_vec();
    file.tracked = true;
    let mut hakan = project_on(&tasks(&[in_progress("T-1")]), HAKAN, repo.handle());
    let first = |base: Option<&str>, line: u32| FirstLiveComment {
        base: base.map(Into::into),
        path: Some("a.md".into()),
        lines: Some((line, line)),
        side: Side::New,
        quote: None,
        body: "Why this line?".into(),
    };
    let (header, comment) = save_live_review(&mut hakan, &first(None, 4)).unwrap();
    assert_eq!(
        (
            header.reference.0.as_str(),
            header.title.as_str(),
            header.status,
            header.baseline.as_ref()
        ),
        ("CR-1", "Live review", Status::Live, Some(&id("next")))
    );
    assert_eq!(comment, CommentId("c1".into()));
    let saved = review(&hakan, "CR-1");
    assert!(saved.rounds.is_empty(), "a live review has no round");
    assert_eq!(saved.chains.len(), 1);
    let anchor = &saved.chains[0].anchor;
    assert_eq!((anchor.round, anchor.lines), (None, Some((4, 4))));
    assert_eq!(saved.chains[0].comments[0].body, "Why this line?");
    // Against another base: that one
    let (based, _) = save_live_review(&mut hakan, &first(Some("base"), 2)).unwrap();
    assert_eq!(
        (based.reference.0.as_str(), based.baseline.as_ref()),
        ("CR-2", Some(&id("base")))
    );
}

/// ATM-628: a first comment refused (empty, on a file the working copy hasn't, against a base that isn't a commit)
/// saves nothing
#[test]
fn a_refused_first_comment_saves_nothing() {
    use atm_vcs::fake::FakeRepository;
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.md", Some(b"1\n"))]);
    let mut hakan = project_on(&tasks(&[in_progress("T-1")]), HAKAN, repo.handle());
    let first = |base: Option<&str>, path: &str, body: &str| FirstLiveComment {
        base: base.map(Into::into),
        path: Some(path.into()),
        lines: Some((1, 1)),
        side: Side::New,
        quote: None,
        body: body.into(),
    };
    let empty = save_live_review(&mut hakan, &first(None, "a.md", " ")).unwrap_err();
    assert_eq!(empty.to_string(), "the comment is empty");
    let gone = save_live_review(&mut hakan, &first(None, "gone.md", "Here.")).unwrap_err();
    assert!(gone.to_string().contains("gone.md"), "{gone}");
    let nowhere =
        save_live_review(&mut hakan, &first(Some("nowhere"), "a.md", "Here.")).unwrap_err();
    assert!(
        nowhere.to_string().contains("isn't a commit here"),
        "{nowhere}"
    );
    assert!(!has_review(&hakan, "CR-1"), "nothing saved");
}

/// ATM-1123: a live review's baseline changes to the commit a revision names here; an empty revision, one that isn't a
/// commit, or a review that isn't live is refused, and leaves it as it was
#[test]
fn a_live_reviews_baseline_changes_to_the_commit_a_revision_names() {
    use atm_vcs::fake::{FakeRepository, id};
    let mut repo = FakeRepository::default();
    repo.commit_on_head("first", "first", &[("a.md", Some(b"1\n"))]);
    repo.commit_on_head("second", "second", &[("a.md", Some(b"1\n2\n"))]);
    let mut hakan = project_on(&tasks(&[in_progress("T-1")]), HAKAN, repo.handle());
    let opening = ReviewOpening {
        title: "As it is".into(),
        summary: String::new(),
        tasks: Vec::new(),
        reviewers: Vec::new(),
        start: ReviewStart::Live,
        change: ChangeToReview::default(),
    };
    open_review(&mut hakan, opening).unwrap();
    let to = |rev: &str| ReviewBaseline {
        baseline: rev.into(),
    };
    let header = set_review_baseline(&mut hakan, &cr1(), &to(" first ")).unwrap();
    assert_eq!(header.baseline, Some(id("first")));
    for (rev, words) in [
        ("  ", "the baseline is empty"),
        ("nowhere", "isn't a commit here"),
    ] {
        let refused = set_review_baseline(&mut hakan, &cr1(), &to(rev)).unwrap_err();
        assert!(refused.to_string().contains(words), "{refused}");
    }
    close_review(
        &mut hakan,
        &cr1(),
        &ReviewClosing {
            status: Status::Closed,
            reason: "Seen.".into(),
            reject_tasks: false,
            skip_tasks: false,
        },
    )
    .unwrap();
    let closed = set_review_baseline(&mut hakan, &cr1(), &to("second")).unwrap_err();
    assert!(
        closed.to_string().contains("can't change its baseline"),
        "{closed}"
    );
    assert_eq!(review(&hakan, "CR-1").header.baseline, Some(id("first")));
}

#[test]
fn a_person_pokes_a_review_with_or_without_a_message() {
    let hakan = reviewed();
    let quiet = poke_review(&hakan, &cr1(), &NewPoke::default()).unwrap();
    let said = poke_review(
        &hakan,
        &cr1(),
        &NewPoke {
            body: Some("  Where are we?  ".into()),
        },
    )
    .unwrap();
    let pokes: Vec<(String, String, bool)> = review(&hakan, "CR-1")
        .comments()
        .map(|c| (c.id.0.clone(), c.body.clone(), c.poke))
        .collect();
    assert_eq!(
        pokes,
        [
            (quiet.0, String::new(), true),
            (said.0, "Where are we?".into(), true)
        ]
    );
}

#[test]
fn a_reply_answers_a_comment_and_its_text_is_checked() {
    let hakan = reviewed();
    add_comment(&hakan, &cr1(), comment("Why?", None)).unwrap();
    let agent = as_actor(hakan, AGENT);
    let reply = reply_to_comment(
        &agent,
        &cr1(),
        &CommentId("c1".into()),
        &NewReply {
            body: "Because.".into(),
        },
    )
    .unwrap();
    assert_eq!(reply.0, "c2");
    assert_eq!(
        review(&agent, "CR-1").chains[0].comments[0].replies[0].body,
        "Because."
    );
    assert_eq!(
        reply_to_comment(
            &agent,
            &cr1(),
            &CommentId("c1".into()),
            &NewReply {
                body: String::new()
            }
        )
        .unwrap_err()
        .to_string(),
        "the reply is empty"
    );
}

#[test]
fn a_comment_s_text_or_its_resolved_box_is_changed_one_at_a_time() {
    let hakan = reviewed();
    add_comment(&hakan, &cr1(), comment("Why?", None)).unwrap();
    let c1 = CommentId("c1".into());
    let edit = CommentUpdate {
        body: Some("Why so?".into()),
        resolved: None,
    };
    update_comment(&hakan, &cr1(), &c1, edit).unwrap();
    let resolve = CommentUpdate {
        body: None,
        resolved: Some(true),
    };
    update_comment(&hakan, &cr1(), &c1, resolve).unwrap();
    let chain = &review(&hakan, "CR-1").chains[0];
    assert_eq!(
        (chain.comments[0].body.as_str(), chain.comments[0].resolved),
        ("Why so?", Some(true))
    );
    for both_or_none in [
        CommentUpdate {
            body: Some("x".into()),
            resolved: Some(false),
        },
        CommentUpdate::default(),
    ] {
        assert_eq!(
            update_comment(&hakan, &cr1(), &c1, both_or_none)
                .unwrap_err()
                .to_string(),
            "change the comment's body or its resolved box, one of them"
        );
    }
}

#[test]
fn a_decision_is_sent_with_the_persons_drafts_and_its_tasks_follow() {
    let mut hakan = reviewed();
    add_draft(
        &hakan,
        &cr1(),
        NewDraft {
            body: "Small thing.".into(),
            ..NewDraft::default()
        },
    )
    .unwrap();
    let header = submit_decision(
        &mut hakan,
        &cr1(),
        &decision(DecisionKind::RequestChanges, Some("Fix it.")),
    )
    .unwrap();
    assert_eq!(header.status, Status::ChangesRequested);
    assert_eq!(list_drafts(&hakan, &cr1()).unwrap(), Vec::new());
    let bodies: Vec<String> = review(&hakan, "CR-1")
        .comments()
        .map(|c| c.body.clone())
        .collect();
    assert_eq!(bodies, ["Small thing.", "Fix it."]);
    assert_eq!(
        crate::reviews::test_support::task(&hakan, "T-1")["review_state"],
        "changes_requested"
    );
}

#[test]
fn a_comment_with_no_words_of_its_own_only_sends_the_drafts_and_needs_some() {
    let mut hakan = reviewed();
    let publish = decision(DecisionKind::Comment, None);
    assert_eq!(
        submit_decision(&mut hakan, &cr1(), &publish)
            .unwrap_err()
            .to_string(),
        "a comment on the review needs its text, or drafts to send"
    );
    add_draft(
        &hakan,
        &cr1(),
        NewDraft {
            body: "Look.".into(),
            ..NewDraft::default()
        },
    )
    .unwrap();
    let header = submit_decision(&mut hakan, &cr1(), &publish).unwrap();
    assert_eq!(header.status, Status::Waiting);
    assert_eq!(review(&hakan, "CR-1").comments().count(), 1);
}

/// ATM-1135: an approval is refused with a draft comment still to send, which would be open, and nothing is sent
#[test]
fn an_approval_is_refused_with_a_draft_comment_still_to_send_and_nothing_is_sent() {
    let mut hakan = reviewed();
    add_draft(
        &hakan,
        &cr1(),
        NewDraft {
            body: "Open question.".into(),
            ..NewDraft::default()
        },
    )
    .unwrap();
    let refused = submit_decision(&mut hakan, &cr1(), &decision(DecisionKind::Approve, None))
        .unwrap_err()
        .to_string();
    assert!(refused.contains("d1 (your draft)"), "{refused}");
    assert_eq!(list_drafts(&hakan, &cr1()).unwrap().len(), 1);
    assert_eq!(review(&hakan, "CR-1").header.status, Status::Waiting);
    assert_eq!(review(&hakan, "CR-1").comments().count(), 0);
}

/// A decision the review's rules refuse sends no draft
#[test]
fn a_refused_decision_sends_no_draft() {
    let mut hakan = reviewed();
    let send_back = decision(DecisionKind::RequestChanges, Some("Fix it."));
    submit_decision(&mut hakan, &cr1(), &send_back).unwrap();
    let comments = review(&hakan, "CR-1").comments().count();
    add_draft(
        &hakan,
        &cr1(),
        NewDraft {
            body: "Again.".into(),
            ..NewDraft::default()
        },
    )
    .unwrap();
    // Sent back already: not sent back again
    assert!(submit_decision(&mut hakan, &cr1(), &send_back).is_err());
    assert_eq!(list_drafts(&hakan, &cr1()).unwrap().len(), 1);
    assert_eq!(review(&hakan, "CR-1").comments().count(), comments);
}

/// Hakan's first draft on CR-1 made a reply to c9, which CR-1 hasn't: a comment gone between writing the draft and
/// sending it, as another's change can make it
fn first_draft_answers_a_gone_comment(hakan: &Project) {
    let key = atm_db::DraftKey {
        project: hakan.root().map(std::path::Path::to_path_buf),
        review: review(hakan, "CR-1").header.id,
        person: HAKAN.into(),
    };
    hakan
        .runtime()
        .draft_store()
        .update(&key, &mut |kept| {
            kept.drafts[0].place = atm_common::review_draft::Place::Reply {
                to: CommentId("c9".into()),
            };
            Ok(())
        })
        .unwrap();
}

/// ATM-1127: a draft refused when sent stays, with its reason; the rest go; the decision waits for it, for each kind
/// an open comment doesn't refuse first (an approval is refused before any draft goes: ATM-1135)
#[test]
fn a_draft_refused_when_sent_holds_the_decision_but_not_the_other_drafts() {
    for kind in [DecisionKind::RequestChanges, DecisionKind::Comment] {
        let mut hakan = reviewed();
        let c1 = add_comment(&hakan, &cr1(), comment("Why?", None)).unwrap();
        let reply = NewDraft {
            reply_to: Some(c1),
            body: "Refused when sent.".into(),
            ..NewDraft::default()
        };
        add_draft(&hakan, &cr1(), reply).unwrap();
        let other = NewDraft {
            body: "Sent.".into(),
            ..NewDraft::default()
        };
        add_draft(&hakan, &cr1(), other).unwrap();
        first_draft_answers_a_gone_comment(&hakan);
        let message = submit_decision(&mut hakan, &cr1(), &decision(kind, Some("Words.")))
            .unwrap_err()
            .to_string();
        assert!(
            message.starts_with("1 sent, 1 kept as drafts, each with its reason: d1: "),
            "{kind:?}: {message}"
        );
        assert!(
            message.contains("Your decision wasn't sent"),
            "{kind:?}: {message}"
        );
        assert_eq!(
            review(&hakan, "CR-1").header.status,
            Status::Waiting,
            "{kind:?}"
        );
        let bodies: Vec<String> = review(&hakan, "CR-1")
            .comments()
            .map(|c| c.body.clone())
            .collect();
        assert_eq!(bodies, ["Why?", "Sent."], "{kind:?}: no decision's words");
        let left = list_drafts(&hakan, &cr1()).unwrap();
        assert_eq!(left.len(), 1, "{kind:?}");
        assert!(left[0].refusal.is_some(), "{kind:?}");
    }
}

#[test]
fn publishing_drafts_alone_keeps_a_refused_one_and_says_so_with_no_decision_to_hold() {
    let mut hakan = reviewed();
    let c1 = add_comment(&hakan, &cr1(), comment("Why?", None)).unwrap();
    let reply = NewDraft {
        reply_to: Some(c1),
        body: "Refused when sent.".into(),
        ..NewDraft::default()
    };
    add_draft(&hakan, &cr1(), reply).unwrap();
    first_draft_answers_a_gone_comment(&hakan);
    let message = submit_decision(&mut hakan, &cr1(), &decision(DecisionKind::Comment, None))
        .unwrap_err()
        .to_string();
    assert!(message.starts_with("0 sent, 1 kept as drafts"), "{message}");
    assert!(!message.contains("decision"), "{message}");
}

#[test]
fn an_agents_decision_has_no_drafts_to_send() {
    // A review an agent reviews: another agent named its reviewer
    let mut p = project(&tasks(&[in_progress("T-1")]), AGENT);
    let mut reviewed_by_agent = new_review(&["T-1"], Status::Waiting, Some(AGENT));
    reviewed_by_agent.reviewers = vec!["claude:2".into()];
    create(&mut p, reviewed_by_agent).unwrap();
    let mut other = as_actor(p, "claude:2");
    let header = submit_decision(
        &mut other,
        &cr1(),
        &decision(DecisionKind::Comment, Some("Noted.")),
    )
    .unwrap();
    assert_eq!(header.status, Status::Waiting);
}

#[test]
fn a_page_closes_a_review_and_names_its_tasks_as_a_whole() {
    let mut hakan = reviewed();
    let tasks_now = set_review_tasks(
        &mut hakan,
        &cr1(),
        &ReviewTasks {
            tasks: vec!["T-2".into()],
        },
    )
    .unwrap();
    assert_eq!(
        tasks_now.tasks,
        ["T-2"].map(|t| atm_common::TaskHandle::parse(t).unwrap())
    );
    let closing = ReviewClosing {
        status: Status::Closed,
        reason: "Not needed.".into(),
        reject_tasks: false,
        skip_tasks: false,
    };
    assert_eq!(
        close_review(&mut hakan, &cr1(), &closing).unwrap().status,
        Status::Closed
    );
    // Closed already: the review's rules refuse it, nothing changed
    let again = close_review(&mut hakan, &cr1(), &closing).unwrap_err();
    assert_ne!(again.to_string(), "");
}

/// ATM-1111: the page reopens an ended review with why; an empty reason or a review that hasn't ended is refused
#[test]
fn a_page_reopens_an_ended_review_with_a_reason() {
    let mut hakan = reviewed();
    let reopening = |reason: &str| ReviewReopening {
        reason: reason.into(),
    };
    let waiting = reopen_review(&mut hakan, &cr1(), &reopening("Again.")).unwrap_err();
    assert!(
        waiting.to_string().contains("can't be reopened"),
        "{waiting}"
    );
    let closing = ReviewClosing {
        status: Status::Closed,
        reason: "Not needed.".into(),
        reject_tasks: false,
        skip_tasks: false,
    };
    close_review(&mut hakan, &cr1(), &closing).unwrap();
    assert_eq!(
        reopen_review(&mut hakan, &cr1(), &reopening(" "))
            .unwrap_err()
            .to_string(),
        "the reason is empty"
    );
    assert_eq!(review(&hakan, "CR-1").header.status, Status::Closed);
    assert_eq!(
        reopen_review(&mut hakan, &cr1(), &reopening("Needed after all."))
            .unwrap()
            .status,
        Status::Waiting
    );
}
