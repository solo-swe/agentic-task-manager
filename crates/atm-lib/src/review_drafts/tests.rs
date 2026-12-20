//! A person's drafts on a review, kept in the runtime's memory and sent to the in-memory review store: where each
//! goes once sent, their numbers, what is refused, and sending them in order, a failure keeping it and those after.

use atm_common::Error;
use atm_common::review::{FileChange, FileStatus};
use atm_common::review_draft::{Draft, DraftId, Place, Refusal};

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

fn on_file(path: &str, lines: (u32, u32)) -> NewDraft {
    NewDraft {
        path: Some(path.into()),
        lines: Some(lines),
        ..draft("On it.")
    }
}

#[test]
fn a_draft_comment_is_placed_on_the_latest_round_unless_one_is_named() {
    let p = reviewed();
    let first = add_draft(&p, &cr1(), on_file("a.rs", (3, 4))).unwrap();
    assert_eq!(
        first,
        Draft {
            id: DraftId("d1".to_string()),
            at: atm_common::Instant::parse("2026-05-01T08:00:00Z").unwrap(),
            body: "On it.".into(),
            place: Place::Comment {
                path: Some("a.rs".into()),
                lines: Some((3, 4)),
                side: Side::New,
                quote: None,
                round: Some(1),
            },
            unfinished: false,
            refusal: None,
        }
    );
    assert!(first.is_top_level());
    let named = NewDraft {
        round: Some(1),
        ..draft("Round one.")
    };
    assert_eq!(add_draft(&p, &cr1(), named).unwrap().id.0, "d2");
    let missing = NewDraft {
        round: Some(5),
        ..draft("x")
    };
    assert_eq!(
        add_draft(&p, &cr1(), missing).unwrap_err().to_string(),
        "CR-1 has no round 5"
    );
}

/// ATM-1123: a live review has no round: a draft on it is on none, a round named or not, and is anchored when it is
/// sent
#[test]
fn a_draft_on_a_live_review_is_on_no_round_and_placed_when_it_is_sent() {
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
    let reply = NewDraft {
        reply_to: Some(atm_common::review::CommentId("c1".to_string())),
        ..draft("Because.")
    };
    let added = add_draft(&p, &cr1(), reply).unwrap();
    assert_eq!(
        added.place,
        Place::Reply {
            to: atm_common::review::CommentId("c1".to_string())
        }
    );
    assert!(!added.is_top_level(), "a reply opens no chain");
    let placed = NewDraft {
        reply_to: Some(atm_common::review::CommentId("c1".to_string())),
        path: Some("a.rs".into()),
        ..draft("x")
    };
    assert_eq!(
        add_draft(&p, &cr1(), placed).unwrap_err().to_string(),
        "a reply is placed by the comment it answers: give no file, lines, quote or round"
    );
    let to_none = NewDraft {
        reply_to: Some(atm_common::review::CommentId("c9".to_string())),
        ..draft("x")
    };
    assert_eq!(
        add_draft(&p, &cr1(), to_none).unwrap_err(),
        Error::NotFound("CR-1 has no comment c9".into())
    );
}

#[test]
fn an_agent_an_empty_text_or_an_ended_review_takes_no_draft() {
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
fn drafts_are_each_persons_own_and_listed_oldest_first() {
    let p = reviewed();
    add_draft(&p, &cr1(), draft("One.")).unwrap();
    add_draft(&p, &cr1(), draft("Two.")).unwrap();
    let ids: Vec<String> = list_drafts(&p, &cr1())
        .unwrap()
        .into_iter()
        .map(|d| d.id.0)
        .collect();
    assert_eq!(ids, ["d1", "d2"]);
    let ebru = as_actor(p, "Ebru");
    assert_eq!(list_drafts(&ebru, &cr1()).unwrap(), Vec::new());
}

#[test]
fn a_drafts_text_is_changed_and_a_draft_thrown_away_never_gives_its_number_again() {
    let p = reviewed();
    add_draft(&p, &cr1(), draft("One.")).unwrap();
    let changed = update_draft(
        &p,
        &cr1(),
        &DraftId("d1".into()),
        &DraftUpdate {
            body: "Uno.".into(),
        },
    )
    .unwrap();
    assert_eq!(changed.body, "Uno.");
    assert_eq!(list_drafts(&p, &cr1()).unwrap()[0].body, "Uno.");
    remove_draft(&p, &cr1(), &DraftId("d1".into())).unwrap();
    assert_eq!(list_drafts(&p, &cr1()).unwrap(), Vec::new());
    assert_eq!(add_draft(&p, &cr1(), draft("Two.")).unwrap().id.0, "d2");
    let none = Error::NotFound("you have no draft d9 on CR-1".into());
    assert_eq!(
        update_draft(
            &p,
            &cr1(),
            &DraftId("d9".into()),
            &DraftUpdate { body: "x".into() }
        )
        .unwrap_err(),
        none
    );
    assert_eq!(
        remove_draft(&p, &cr1(), &DraftId("d9".into())).unwrap_err(),
        none
    );
    assert_eq!(
        update_draft(
            &p,
            &cr1(),
            &DraftId("d2".into()),
            &DraftUpdate {
                body: String::new()
            }
        )
        .unwrap_err()
        .to_string(),
        "the draft is empty"
    );
}

#[test]
fn drafts_are_sent_in_the_order_written_each_as_its_comment_or_reply_and_unfinished_ones_stay() {
    let p = reviewed();
    add_draft(&p, &cr1(), draft("On it.")).unwrap();
    let reply = NewDraft {
        reply_to: Some(atm_common::review::CommentId("c1".to_string())),
        ..draft("Because.")
    };
    add_draft(&p, &cr1(), reply).unwrap();
    let typing = NewDraft {
        unfinished: true,
        ..draft("Half a")
    };
    add_draft(&p, &cr1(), typing).unwrap();
    let delivery = send_drafts(&p, &cr1()).unwrap();
    assert_eq!((delivery.sent.len(), delivery.kept.len()), (2, 0));
    let left = list_drafts(&p, &cr1()).unwrap();
    assert_eq!(
        (left.len(), left[0].id.0.as_str(), left[0].unfinished),
        (1, "d3", true)
    );
    let sent_review = review(&p, "CR-1");
    let bodies: Vec<String> = sent_review.comments().map(|c| c.body.clone()).collect();
    assert_eq!(bodies, ["Why?", "Because.", "On it."]);
}

/// What the review's rule refuses is refused as the draft is written (ATM-1127). On a round that ends at a commit, a
/// file no round changed is taken (ATM-1130): whether the commit has it is version control's, and this one isn't held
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

#[test]
fn a_draft_atm_refuses_when_sent_is_kept_with_its_reason_and_the_rest_are_sent() {
    let hakan = reviewed();
    add_draft(&hakan, &cr1(), draft("One.")).unwrap();
    let reply = NewDraft {
        reply_to: Some(atm_common::review::CommentId("c1".to_string())),
        ..draft("Two.")
    };
    add_draft(&hakan, &cr1(), reply).unwrap();
    add_draft(&hakan, &cr1(), draft("Three.")).unwrap();
    // The comment d2 answers is gone by the time it is sent (another's change): refused then, not when written
    hakan
        .runtime()
        .draft_store()
        .update(&super::opened(&hakan, &cr1()).unwrap().1, &mut |kept| {
            kept.drafts[1].place = Place::Reply {
                to: atm_common::review::CommentId("c9".to_string()),
            };
            Ok(())
        })
        .unwrap();
    let delivery = send_drafts(&hakan, &cr1()).unwrap();
    assert_eq!(delivery.sent.len(), 2, "d1 and d3 sent, past the refusal");
    assert_eq!(delivery.kept.len(), 1);
    assert_eq!(delivery.kept[0].id, DraftId("d2".into()));
    let left = list_drafts(&hakan, &cr1()).unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].id, DraftId("d2".into()));
    assert_eq!(left[0].refusal, Some(delivery.kept[0].refusal.clone()));
    assert_eq!(
        delivery.kept_message(),
        format!(
            "2 sent, 1 kept as drafts, each with its reason: d2: {}",
            delivery.kept[0].refusal
        )
    );
    let bodies: Vec<String> = review(&hakan, "CR-1")
        .comments()
        .map(|c| c.body.clone())
        .collect();
    assert_eq!(bodies, ["Why?", "One.", "Three."]);
    // Sent again unchanged, it is refused again; changed, its refusal goes until the next send
    assert_eq!(send_drafts(&hakan, &cr1()).unwrap().kept.len(), 1);
    let changed = update_draft(
        &hakan,
        &cr1(),
        &DraftId("d2".into()),
        &DraftUpdate {
            body: "Two, again.".into(),
        },
    )
    .unwrap();
    assert_eq!(changed.refusal, None::<Refusal>);
}
