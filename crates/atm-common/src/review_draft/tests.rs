//! A draft's place, its ID and the list a person's drafts are kept in: numbered after the last given, a finished
//! comment the only kind that opens a chain, kept without `unfinished` when finished.

use super::{Draft, DraftId, DraftList, Place, Refusal};
use crate::Instant;
use crate::review::{CommentId, Side};

fn at() -> Instant {
    Instant::parse("2026-05-01T08:00:00Z").unwrap()
}

fn on_review() -> Place {
    Place::Comment {
        path: None,
        lines: None,
        side: Side::New,
        quote: None,
        round: Some(1),
    }
}

#[test]
fn a_draft_is_numbered_after_the_last_given_even_with_none_left() {
    let mut list = DraftList::default();
    let first = list.push(at(), "One.".into(), on_review(), false);
    assert_eq!(first.id, DraftId("d1".into()));
    assert_eq!(list.drafts, vec![first]);
    list.drafts.clear();
    let second = list.push(at(), "Two.".into(), on_review(), false);
    assert_eq!(second.id.to_string(), "d2");
}

#[test]
fn only_a_finished_comment_opens_a_chain() {
    let draft = |place: Place, unfinished: bool| Draft {
        id: DraftId("d1".into()),
        at: at(),
        body: "x".into(),
        place,
        unfinished,
        refusal: None,
    };
    assert!(draft(on_review(), false).is_top_level());
    assert!(!draft(on_review(), true).is_top_level());
    let reply = Place::Reply {
        to: CommentId("c1".into()),
    };
    assert!(!draft(reply, false).is_top_level());
}

#[test]
fn a_finished_draft_is_kept_without_unfinished_and_read_back_the_same() {
    let mut list = DraftList::default();
    list.push(at(), "One.".into(), on_review(), false);
    list.push(
        at(),
        "Hal".into(),
        Place::Reply {
            to: CommentId("c1".into()),
        },
        true,
    );
    let text = serde_json::to_string(&list).unwrap();
    assert_eq!(text.matches("unfinished").count(), 1, "{text}");
    assert_eq!(serde_json::from_str::<DraftList>(&text).unwrap(), list);
}

#[test]
fn a_refusal_is_kept_on_its_draft_only_when_there_is_one_and_a_file_from_before_reads_without_it() {
    let mut list = DraftList::default();
    list.push(at(), "One.".into(), on_review(), false);
    list.push(at(), "Two.".into(), on_review(), false);
    list.drafts[1].refusal = Some(Refusal("CR-1 has no comment c9".into()));
    let text = serde_json::to_string(&list).unwrap();
    assert_eq!(text.matches("refusal").count(), 1, "{text}");
    assert_eq!(serde_json::from_str::<DraftList>(&text).unwrap(), list);
    assert_eq!(
        list.drafts[1].refusal.as_ref().unwrap().to_string(),
        "CR-1 has no comment c9"
    );
    // A drafts file written before refusals were kept
    let before = r#"{"next":1,"drafts":[{"id":"d1","at":"2026-05-01T08:00:00Z","body":"x","kind":"reply","to":"c1"}]}"#;
    let read: DraftList = serde_json::from_str(before).unwrap();
    assert_eq!(read.drafts[0].refusal, None);
}
