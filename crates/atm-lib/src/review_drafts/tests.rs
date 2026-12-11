//! A person's drafts on a review, kept in a folder of the test's own and sent to the in-memory review store: where each
//! goes once sent, their numbers, what is refused, and sending them in order, a failure keeping it and those after.

use atm_common::Error;

use super::{
    Draft, DraftId, DraftUpdate, Drafts, NewDraft, Place, add_draft_in, list_drafts_in,
    remove_draft_in, send_drafts_in, update_draft_in,
};
use crate::project::Project;
use crate::review_requests::{NewComment, add_comment};
use crate::reviews::test_support::{
    AGENT, HAKAN, as_actor, in_progress, new_review, project, review, tasks,
};
use crate::reviews::{ReviewRef, Side, Status, close, create};
use atm_common::test_dir::TestDir;

fn cr1() -> ReviewRef {
    ReviewRef("CR-1".into())
}

/// CR-1 of T-1, by the agent, open; Hakan's turn, with a comment c1 of his on it
fn reviewed() -> Project {
    let mut p = project(&tasks(&[in_progress("T-1")]), AGENT);
    create(&mut p, new_review(&["T-1"], Status::Waiting, Some(AGENT))).unwrap();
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
    let (dir, p) = (TestDir::new(), reviewed());
    let drafts = Drafts::at(dir.path());
    let first = add_draft_in(&p, &cr1(), on_file("a.rs", (3, 4)), &drafts).unwrap();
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
        }
    );
    assert!(first.is_top_level());
    let named = NewDraft {
        round: Some(1),
        ..draft("Round one.")
    };
    assert_eq!(add_draft_in(&p, &cr1(), named, &drafts).unwrap().id.0, "d2");
    let missing = NewDraft {
        round: Some(5),
        ..draft("x")
    };
    assert_eq!(
        add_draft_in(&p, &cr1(), missing, &drafts)
            .unwrap_err()
            .to_string(),
        "CR-1 has no round 5"
    );
}

#[test]
fn a_draft_on_a_live_review_about_what_is_there_now_is_placed_when_it_is_sent() {
    let dir = TestDir::new();
    let mut p = project(&tasks(&[in_progress("T-1")]), HAKAN);
    create(&mut p, new_review(&["T-1"], Status::Live, Some(HAKAN))).unwrap();
    let added = add_draft_in(&p, &cr1(), draft("Now."), &Drafts::at(dir.path())).unwrap();
    assert!(
        matches!(added.place, Place::Comment { round: None, .. }),
        "{:?}",
        added.place
    );
}

#[test]
fn a_draft_reply_is_placed_by_the_comment_it_answers() {
    let (dir, p) = (TestDir::new(), reviewed());
    let drafts = Drafts::at(dir.path());
    let reply = NewDraft {
        reply_to: Some(atm_common::review::CommentId("c1".to_string())),
        ..draft("Because.")
    };
    let added = add_draft_in(&p, &cr1(), reply, &drafts).unwrap();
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
        add_draft_in(&p, &cr1(), placed, &drafts)
            .unwrap_err()
            .to_string(),
        "a reply is placed by the comment it answers: give no file, lines, quote or round"
    );
    let to_none = NewDraft {
        reply_to: Some(atm_common::review::CommentId("c9".to_string())),
        ..draft("x")
    };
    assert_eq!(
        add_draft_in(&p, &cr1(), to_none, &drafts).unwrap_err(),
        Error::NotFound("CR-1 has no comment c9".into())
    );
}

#[test]
fn an_agent_an_empty_text_or_an_ended_review_takes_no_draft() {
    let (dir, p) = (TestDir::new(), reviewed());
    let drafts = Drafts::at(dir.path());
    assert_eq!(
        add_draft_in(&p, &cr1(), draft(" "), &drafts)
            .unwrap_err()
            .to_string(),
        "the draft is empty"
    );
    let agent = as_actor(p, AGENT);
    let refused =
        "a person drafts a review's comments: an agent comments at once (atm review comment)";
    assert_eq!(
        add_draft_in(&agent, &cr1(), draft("x"), &drafts)
            .unwrap_err()
            .to_string(),
        refused
    );
    assert_eq!(
        list_drafts_in(&agent, &cr1(), &drafts)
            .unwrap_err()
            .to_string(),
        refused
    );
    let mut hakan = as_actor(agent, HAKAN);
    close(&mut hakan, &cr1(), "done", false).unwrap();
    assert_eq!(
        add_draft_in(&hakan, &cr1(), draft("x"), &drafts)
            .unwrap_err()
            .to_string(),
        "CR-1 is closed: it can't take drafts"
    );
    assert!(add_draft_in(&hakan, &ReviewRef("CR-9".into()), draft("x"), &drafts).is_err());
}

#[test]
fn drafts_are_each_persons_own_and_listed_oldest_first() {
    let (dir, p) = (TestDir::new(), reviewed());
    let drafts = Drafts::at(dir.path());
    add_draft_in(&p, &cr1(), draft("One."), &drafts).unwrap();
    add_draft_in(&p, &cr1(), draft("Two."), &drafts).unwrap();
    let ids: Vec<String> = list_drafts_in(&p, &cr1(), &drafts)
        .unwrap()
        .into_iter()
        .map(|d| d.id.0)
        .collect();
    assert_eq!(ids, ["d1", "d2"]);
    let ebru = as_actor(p, "Ebru");
    assert_eq!(list_drafts_in(&ebru, &cr1(), &drafts).unwrap(), Vec::new());
}

#[test]
fn a_drafts_text_is_changed_and_a_draft_thrown_away_never_gives_its_number_again() {
    let (dir, p) = (TestDir::new(), reviewed());
    let drafts = Drafts::at(dir.path());
    add_draft_in(&p, &cr1(), draft("One."), &drafts).unwrap();
    let changed = update_draft_in(
        &p,
        &cr1(),
        &DraftId("d1".into()),
        &DraftUpdate {
            body: "Uno.".into(),
        },
        &drafts,
    )
    .unwrap();
    assert_eq!(changed.body, "Uno.");
    assert_eq!(list_drafts_in(&p, &cr1(), &drafts).unwrap()[0].body, "Uno.");
    remove_draft_in(&p, &cr1(), &DraftId("d1".into()), &drafts).unwrap();
    assert_eq!(list_drafts_in(&p, &cr1(), &drafts).unwrap(), Vec::new());
    assert_eq!(
        add_draft_in(&p, &cr1(), draft("Two."), &drafts)
            .unwrap()
            .id
            .0,
        "d2"
    );
    let none = Error::NotFound("you have no draft d9 on CR-1".into());
    assert_eq!(
        update_draft_in(
            &p,
            &cr1(),
            &DraftId("d9".into()),
            &DraftUpdate { body: "x".into() },
            &drafts
        )
        .unwrap_err(),
        none
    );
    assert_eq!(
        remove_draft_in(&p, &cr1(), &DraftId("d9".into()), &drafts).unwrap_err(),
        none
    );
    assert_eq!(
        update_draft_in(
            &p,
            &cr1(),
            &DraftId("d2".into()),
            &DraftUpdate {
                body: String::new()
            },
            &drafts
        )
        .unwrap_err()
        .to_string(),
        "the draft is empty"
    );
}

#[test]
fn drafts_are_sent_in_the_order_written_each_as_its_comment_or_reply_and_unfinished_ones_stay() {
    let (dir, p) = (TestDir::new(), reviewed());
    let drafts = Drafts::at(dir.path());
    add_draft_in(&p, &cr1(), draft("On it."), &drafts).unwrap();
    let reply = NewDraft {
        reply_to: Some(atm_common::review::CommentId("c1".to_string())),
        ..draft("Because.")
    };
    add_draft_in(&p, &cr1(), reply, &drafts).unwrap();
    let typing = NewDraft {
        unfinished: true,
        ..draft("Half a")
    };
    add_draft_in(&p, &cr1(), typing, &drafts).unwrap();
    let sent = send_drafts_in(&p, &cr1(), &drafts).unwrap();
    assert_eq!(sent.len(), 2);
    let left = list_drafts_in(&p, &cr1(), &drafts).unwrap();
    assert_eq!(
        (left.len(), left[0].id.0.as_str(), left[0].unfinished),
        (1, "d3", true)
    );
    let sent_review = review(&p, "CR-1");
    let bodies: Vec<String> = sent_review.comments().map(|c| c.body.clone()).collect();
    assert_eq!(bodies, ["Why?", "Because.", "On it."]);
}

#[test]
fn a_draft_that_cant_be_sent_is_kept_with_those_after_it_and_named() {
    let (dir, mut hakan) = (TestDir::new(), reviewed());
    let drafts = Drafts::at(dir.path());
    add_draft_in(&hakan, &cr1(), draft("One."), &drafts).unwrap();
    add_draft_in(&hakan, &cr1(), draft("Two."), &drafts).unwrap();
    // The review ends between the drafts and their sending: it takes no comment, so the first isn't sent
    close(&mut hakan, &cr1(), "done", false).unwrap();
    let refused = send_drafts_in(&hakan, &cr1(), &drafts)
        .unwrap_err()
        .to_string();
    assert!(
        refused.starts_with("your draft d1 wasn't sent (0 sent before it): "),
        "{refused}"
    );
    let left: Vec<String> = list_drafts_in(&hakan, &cr1(), &drafts)
        .unwrap()
        .into_iter()
        .map(|d| d.id.0)
        .collect();
    assert_eq!(left, ["d1", "d2"]);
}

#[test]
fn drafts_that_cant_be_read_are_said_so() {
    let (dir, p) = (TestDir::new(), reviewed());
    let drafts = Drafts::at(dir.path());
    add_draft_in(&p, &cr1(), draft("One."), &drafts).unwrap();
    for entry in std::fs::read_dir(dir.path()).unwrap().flatten() {
        if entry.path().extension().is_some_and(|e| e == "json") {
            std::fs::write(entry.path(), "not json").unwrap();
        }
    }
    let error = list_drafts_in(&p, &cr1(), &drafts).unwrap_err().to_string();
    assert!(
        error.starts_with("the drafts in ") && error.contains("can't be read"),
        "{error}"
    );
    // Where they can't be written: said, the folder that can't be made, or the file
    let blocked = dir.path().join("blocked");
    std::fs::write(&blocked, "a file").unwrap();
    let kept = super::DraftFile::default();
    let error = Drafts::write(&blocked.join("drafts.json"), &kept).unwrap_err();
    assert!(error.to_string().contains("can't be made"), "{error}");
    let folder = dir.path().join("folder.json");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("inside"), "x").unwrap();
    let error = Drafts::write(&folder, &kept).unwrap_err();
    assert!(error.to_string().starts_with("the drafts in "), "{error}");
    std::fs::remove_dir_all(&folder).unwrap();
    std::fs::remove_file(&blocked).unwrap();
    // One that isn't a file at all
    for entry in std::fs::read_dir(dir.path()).unwrap().flatten() {
        if entry.path().extension().is_some_and(|e| e == "json") {
            std::fs::remove_file(entry.path()).unwrap();
            std::fs::create_dir(entry.path()).unwrap();
        }
    }
    let error = list_drafts_in(&p, &cr1(), &drafts).unwrap_err().to_string();
    assert!(
        error.starts_with("the drafts in ") && error.contains("can't be read"),
        "{error}"
    );
}
