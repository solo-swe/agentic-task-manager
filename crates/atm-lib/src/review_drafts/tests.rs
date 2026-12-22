//! A person's drafts on a review: their comments in the in-memory review store in the Draft state. Where each is placed,
//! what is refused, who sees them, and publishing them in order.

use atm_common::Error;
use atm_common::review::{CommentId, FileChange, FileStatus};
use atm_common::review_draft::{Draft, Place};

use super::{
    DraftUpdate, NewDraft, add_draft, list_drafts, remove_draft, send_drafts, update_draft,
};
use crate::project::Project;
use crate::review_requests::{NewComment, add_comment};
use crate::reviews::test_support::{
    AGENT, HAKAN, as_actor, in_progress, new_live, new_review, project, review, tasks,
};
use crate::reviews::{ReviewRef, Side, Status, create, create_live};

fn cr1() -> ReviewRef {
    ReviewRef("CR-1".into())
}

fn c(id: &str) -> CommentId {
    CommentId(id.into())
}

/// CR-1 of T-1, by the agent, open, its round 1 changing a.rs; Hakan's turn, with a comment c1 of his on it
fn reviewed() -> Project {
    let mut p = project(&tasks(&[in_progress("T-1")]), AGENT);
    let mut opened = new_review(&["T-1"], Status::Waiting, Some(AGENT));
    opened.first.files = vec![FileChange {
        path: "a.rs".into(),
        status: FileStatus::Modified,
        binary: false,
    }];
    create(&mut p, opened).unwrap();
    let hakan = as_actor(p, HAKAN);
    add_comment(&hakan, &cr1(), comment("Why?")).unwrap();
    hakan
}

fn comment(body: &str) -> NewComment {
    NewComment {
        path: None,
        lines: None,
        side: Side::New,
        quote: None,
        round: None,
        body: body.into(),
    }
}

fn draft(body: &str) -> NewDraft {
    NewDraft {
        body: body.into(),
        ..NewDraft::default()
    }
}

fn reply(to: &str, body: &str) -> NewDraft {
    NewDraft {
        reply_to: Some(c(to)),
        ..draft(body)
    }
}

fn on_file(path: &str, lines: (u32, u32)) -> NewDraft {
    NewDraft {
        path: Some(path.into()),
        lines: Some(lines),
        ..draft("On it.")
    }
}

/// The bodies of CR-1's comments everyone sees
fn published(p: &Project) -> Vec<String> {
    review(p, "CR-1")
        .comments()
        .map(|c| c.body.clone())
        .collect()
}

#[test]
fn a_draft_comment_is_a_comment_on_the_latest_round_unless_one_is_named() {
    let p = reviewed();
    let first = add_draft(&p, &cr1(), on_file("a.rs", (3, 3))).unwrap();
    assert_eq!(
        first,
        Draft {
            id: c("c2"),
            at: atm_common::Instant::parse("2026-05-01T08:00:00Z").unwrap(),
            body: "On it.".into(),
            place: Place::Comment {
                path: Some("a.rs".into()),
                lines: Some((3, 3)),
                side: Side::New,
                quote: None,
                round: Some(1),
            },
        }
    );
    assert!(first.is_top_level());
    let named = NewDraft {
        round: Some(1),
        ..draft("Round one.")
    };
    assert_eq!(add_draft(&p, &cr1(), named).unwrap().id, c("c3"));
    let missing = NewDraft {
        round: Some(5),
        ..draft("x")
    };
    assert!(add_draft(&p, &cr1(), missing).is_err());
    assert_eq!(published(&p), ["Why?"], "no one else sees a draft");
}

/// ATM-1123: a live review has no round: a draft on it is on none, a round named or not
#[test]
fn a_draft_on_a_live_review_is_on_no_round() {
    let mut p = project(&tasks(&[in_progress("T-1")]), HAKAN);
    create_live(&mut p, new_live(HAKAN)).unwrap();
    for round in [None, Some(1)] {
        let added = add_draft(
            &p,
            &cr1(),
            NewDraft {
                round,
                ..draft("Now.")
            },
        )
        .unwrap();
        assert!(
            matches!(added.place, Place::Comment { round: None, .. }),
            "{:?}",
            added.place
        );
    }
}

#[test]
fn a_draft_reply_is_placed_by_the_comment_it_answers() {
    let p = reviewed();
    let added = add_draft(&p, &cr1(), reply("c1", "Because.")).unwrap();
    assert_eq!(added.place, Place::Reply { to: c("c1") });
    assert!(!added.is_top_level(), "a reply opens no chain");
    let placed = NewDraft {
        path: Some("a.rs".into()),
        ..reply("c1", "x")
    };
    assert_eq!(
        add_draft(&p, &cr1(), placed).unwrap_err().to_string(),
        "a reply is placed by the comment it answers: give no file, lines, quote or round"
    );
    assert!(matches!(
        add_draft(&p, &cr1(), reply("c9", "x")).unwrap_err(),
        Error::NotFound(_)
    ));
    // A draft is no comment to answer
    assert!(matches!(
        add_draft(&p, &cr1(), reply("c2", "x")).unwrap_err(),
        Error::NotFound(_)
    ));
}

#[test]
fn an_agent_an_empty_text_or_no_such_review_takes_no_draft() {
    let p = reviewed();
    assert_eq!(
        add_draft(&p, &cr1(), draft(" ")).unwrap_err().to_string(),
        "the draft is empty"
    );
    let agent = as_actor(p, AGENT);
    let refused =
        "a person drafts a review's comments: an agent comments at once (atm review comment)";
    assert_eq!(
        add_draft(&agent, &cr1(), draft("x"))
            .unwrap_err()
            .to_string(),
        refused
    );
    assert_eq!(
        list_drafts(&agent, &cr1()).unwrap_err().to_string(),
        refused
    );
    let hakan = as_actor(agent, HAKAN);
    assert!(add_draft(&hakan, &ReviewRef("CR-9".into()), draft("x")).is_err());
}

#[test]
fn drafts_are_each_persons_own_and_listed_in_the_order_written() {
    let p = reviewed();
    add_draft(&p, &cr1(), draft("One.")).unwrap();
    add_draft(&p, &cr1(), reply("c1", "Two.")).unwrap();
    let ids: Vec<CommentId> = list_drafts(&p, &cr1())
        .unwrap()
        .into_iter()
        .map(|d| d.id)
        .collect();
    assert_eq!(
        ids,
        [c("c3"), c("c2")],
        "the reply in c1's chain, then c2's"
    );
    let ebru = as_actor(p, "Ebru");
    assert_eq!(list_drafts(&ebru, &cr1()).unwrap(), Vec::new());
    // Nor can another change or remove one
    let none = Error::NotFound("you have no draft c2 on CR-1".into());
    assert_eq!(remove_draft(&ebru, &cr1(), &c("c2")).unwrap_err(), none);
    let update = DraftUpdate { body: "x".into() };
    assert_eq!(
        update_draft(&ebru, &cr1(), &c("c2"), &update).unwrap_err(),
        none
    );
}

#[test]
fn a_drafts_text_is_changed_and_a_draft_removed() {
    let p = reviewed();
    add_draft(&p, &cr1(), draft("One.")).unwrap();
    let update = |body: &str| DraftUpdate { body: body.into() };
    let changed = update_draft(&p, &cr1(), &c("c2"), &update("Uno.")).unwrap();
    assert_eq!(changed.body, "Uno.");
    assert_eq!(list_drafts(&p, &cr1()).unwrap()[0].body, "Uno.");
    assert_eq!(
        update_draft(&p, &cr1(), &c("c2"), &update(""))
            .unwrap_err()
            .to_string(),
        "the draft is empty"
    );
    remove_draft(&p, &cr1(), &c("c2")).unwrap();
    assert_eq!(list_drafts(&p, &cr1()).unwrap(), Vec::new());
    let none = Error::NotFound("you have no draft c9 on CR-1".into());
    assert_eq!(
        update_draft(&p, &cr1(), &c("c9"), &update("x")).unwrap_err(),
        none
    );
    assert_eq!(remove_draft(&p, &cr1(), &c("c9")).unwrap_err(), none);
    // A published comment is no draft to remove
    assert!(remove_draft(&p, &cr1(), &c("c1")).is_err());
}

#[test]
fn drafts_are_published_in_the_order_written() {
    let p = reviewed();
    add_draft(&p, &cr1(), draft("On it.")).unwrap();
    add_draft(&p, &cr1(), reply("c1", "Because.")).unwrap();
    let sent = send_drafts(&p, &cr1()).unwrap();
    assert_eq!(sent, [c("c3"), c("c2")]);
    assert_eq!(list_drafts(&p, &cr1()).unwrap(), Vec::new());
    assert_eq!(published(&p), ["Why?", "Because.", "On it."]);
    assert_eq!(send_drafts(&p, &cr1()).unwrap(), Vec::new(), "none left");
}

/// What the review's rule refuses is refused as the draft is written (ATM-1127)
#[test]
fn a_draft_the_reviews_rule_refuses_is_refused_when_written() {
    let hakan = reviewed();
    let cases: [(NewDraft, &str); 2] = [
        (
            on_file("a.rs", (5, 3)),
            "a comment's lines run from the first to the last, from line 1: not 5-3",
        ),
        (
            on_file("a\nb.rs", (1, 1)),
            "a comment's file can't have a control character (a newline, a tab, …) in its path",
        ),
    ];
    for (new, message) in cases {
        assert_eq!(
            add_draft(&hakan, &cr1(), new).unwrap_err().to_string(),
            message
        );
    }
    assert_eq!(
        list_drafts(&hakan, &cr1()).unwrap(),
        Vec::new(),
        "nothing kept"
    );
    // The file the round shows, one no round changed, and the review as a whole, are taken
    add_draft(&hakan, &cr1(), on_file("a.rs", (1, 2))).unwrap();
    add_draft(&hakan, &cr1(), on_file("nowhere.rs", (1, 2))).unwrap();
    add_draft(&hakan, &cr1(), draft("Overall.")).unwrap();
}
