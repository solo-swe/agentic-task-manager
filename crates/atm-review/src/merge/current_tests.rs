//! The merge of review files in ADR-018's format (CR-520): `comments.md` chain by chain and comment by comment,
//! `review.md` field by field, and the refusal of a side an older atm wrote against one of this format.

use atm_common::review::{
    ChainId, CommentId, NewReview, NewRound, Patch, ReviewId, RoundKind, Status, Takeover,
};
use atm_common::{Actor, Instant, ObjectId, ProjectPath, TaskHandle};
use atm_vcs::{LineNumber, LineOrigin};

use super::{merge_comments, merge_review};
use crate::code_review::ReviewModel;
use crate::code_review::{
    Anchor, Chain, ChainPlace, Comment, CommentContent, CommentKind, CommentState, LivePosition,
    Markdown, Resolution, RoundNumber, Snippet,
};
use crate::files::{comments_md, review_md};
use crate::folder::format::{self, ReviewRecord, comments};

fn at(minute: u32) -> Instant {
    Instant::parse(&format!("2026-12-01T10:{minute:02}:00Z")).unwrap()
}

fn ann() -> Actor {
    Actor::named("Ann")
}

fn agent() -> Actor {
    Actor::named("claude:1")
}

fn comment(id: &str, author: &Actor, minute: u32, body: &str) -> Comment {
    Comment {
        content: CommentContent {
            id: CommentId(id.into()),
            kind: CommentKind::Remark,
            author: author.clone(),
            body: Markdown::new(body),
            state: CommentState::Published,
        },
        at: at(minute),
    }
}

fn live_on(line: u32) -> Anchor {
    Anchor::Live(LivePosition {
        path: ProjectPath::parse("src/a.rs").unwrap(),
        line: LineNumber(line),
        content: "let a = 1;".into(),
    })
}

/// Chain `id`, on line 3 of src/a.rs not committed yet, begun by Ann's `first` at `minute`
fn chain(id: &str, first: &str, minute: u32) -> Chain {
    Chain {
        id: ChainId(id.into()),
        place: ChainPlace {
            anchor: live_on(3),
            made_in: RoundNumber::FIRST,
            snippet: Some(Snippet::new("let a = 1;")),
        },
        first: comment(first, &ann(), minute, &format!("{first} says")),
        replies: Vec::new(),
        resolution: None,
    }
}

fn text(chains: &[Chain]) -> String {
    comments::write(chains, &[], false)
}

/// `comments.md` merged, read back: its chains and the conflicts
fn merged(base: &[Chain], ours: &[Chain], theirs: &[Chain]) -> (Vec<Chain>, Vec<String>) {
    let (merged, conflicts) = merge_comments(&text(base), &text(ours), &text(theirs)).unwrap();
    (comments::read(&merged).chains, conflicts)
}

fn ids(chain: &Chain) -> Vec<&str> {
    chain.comments().map(|c| c.content.id.0.as_str()).collect()
}

#[test]
fn replies_both_branches_added_are_kept_the_others_renumbered_and_in_time_order() {
    let base = chain("t1", "c1", 1);
    let mut ours = base.clone();
    ours.replies.push(comment("c2", &agent(), 5, "Ours."));
    let mut theirs = base.clone();
    theirs.replies.push(comment("c2", &ann(), 3, "Theirs."));
    let (chains, conflicts) = merged(&[base], &[ours], &[theirs]);
    assert_eq!(conflicts, Vec::<String>::new());
    assert_eq!(ids(&chains[0]), ["c1", "c3", "c2"]);
    assert_eq!(chains[0].replies[0].content.body.as_str(), "Theirs.");
}

#[test]
fn a_chain_new_on_both_branches_under_one_id_is_kept_twice_under_two() {
    let ours = chain("t1", "c1", 1);
    let mut theirs = chain("t1", "c1", 2);
    theirs.place.anchor = live_on(9);
    let (chains, _) = merged(&[], &[ours], &[theirs]);
    let named: Vec<(&str, Vec<&str>)> = chains.iter().map(|c| (c.id.0.as_str(), ids(c))).collect();
    assert_eq!(named, [("t1", vec!["c1"]), ("t2", vec!["c2"])]);
    assert_eq!(chains[1].place.anchor, live_on(9));
}

#[test]
fn the_same_chain_added_on_both_branches_is_kept_once() {
    let both = chain("t1", "c1", 1);
    let (chains, _) = merged(
        &[],
        std::slice::from_ref(&both),
        std::slice::from_ref(&both),
    );
    assert_eq!(chains.len(), 1);
}

#[test]
fn a_resolution_is_what_one_branch_changed_open_when_they_disagree_and_ours_when_both_resolved() {
    let by = |who: &Actor, minute: u32| {
        Some(Resolution {
            by: who.clone(),
            at: at(minute),
        })
    };
    for (case, base, ours, theirs, expected) in [
        (
            "resolved on theirs",
            None,
            None,
            by(&ann(), 5),
            by(&ann(), 5),
        ),
        (
            "resolved on ours",
            None,
            by(&agent(), 5),
            None,
            by(&agent(), 5),
        ),
        (
            "resolved on one, reopened on the other",
            by(&ann(), 2),
            None,
            by(&agent(), 6),
            None,
        ),
        (
            "resolved on both",
            None,
            by(&agent(), 5),
            by(&ann(), 6),
            by(&agent(), 5),
        ),
    ] {
        let with = |resolution: Option<Resolution>| Chain {
            resolution,
            ..chain("t1", "c1", 1)
        };
        let (chains, _) = merged(&[with(base)], &[with(ours)], &[with(theirs)]);
        assert_eq!(chains[0].resolution, expected, "{case}");
    }
}

#[test]
fn a_text_edited_on_one_branch_is_taken_and_on_both_is_a_conflict_ours_kept() {
    let base = chain("t1", "c1", 1);
    let edited = |body: &str| {
        let mut edited = base.clone();
        edited.first.content.body = Markdown::new(body);
        edited
    };
    let once = std::slice::from_ref(&base);
    let (chains, conflicts) = merged(once, once, &[edited("Theirs.")]);
    assert_eq!(
        (chains[0].first.content.body.as_str(), conflicts.len()),
        ("Theirs.", 0)
    );
    let (chains, conflicts) = merged(once, &[edited("Ours.")], &[edited("Theirs.")]);
    assert_eq!(chains[0].first.content.body.as_str(), "Ours.");
    assert_eq!(
        conflicts,
        ["comments.md c1: its text changed on both branches (this branch's kept)"]
    );
}

#[test]
fn a_draft_published_on_one_branch_is_published_and_a_new_anchor_taken() {
    let mut base = chain("t1", "c1", 1);
    base.first.content.state = CommentState::Draft;
    let mut theirs = base.clone();
    theirs.first.content.state = CommentState::Published;
    let origin = Anchor::Line(LineOrigin {
        commit: ObjectId::parse(&"a1".repeat(20)).unwrap(),
        path: ProjectPath::parse("src/a.rs").unwrap(),
        line: LineNumber(3),
    });
    theirs.place.anchor = origin.clone();
    let (chains, _) = merged(&[base.clone()], &[base], &[theirs]);
    assert_eq!(
        (chains[0].first.content.state, &chains[0].place.anchor),
        (CommentState::Published, &origin)
    );
}

#[test]
fn a_chain_or_reply_deleted_on_this_branch_stays_deleted() {
    let mut base = chain("t1", "c1", 1);
    base.replies.push(comment("c2", &agent(), 2, "Reply."));
    let kept = chain("t2", "c3", 3);
    let mut without_reply = base.clone();
    without_reply.replies.clear();
    let (chains, _) = merged(
        &[base.clone(), kept.clone()],
        &[without_reply],
        &[base, kept],
    );
    assert_eq!(chains.len(), 1, "t2 deleted here");
    assert_eq!(ids(&chains[0]), ["c1"], "c2 deleted here");
}

#[test]
fn a_live_reviews_chains_stay_live() {
    let ours = chain("t1", "c1", 1);
    let theirs = chain("t2", "c2", 2);
    let (text, _) = merge_comments(
        "",
        &comments::write(&[ours], &[], true),
        &comments::write(&[theirs], &[], true),
    )
    .unwrap();
    assert!(comments::is_live(&text), "{text}");
    assert_eq!(comments::read(&text).chains.len(), 2);
}

#[test]
fn lines_atm_cant_read_are_kept_from_both_branches_once() {
    let one = text(&[chain("t1", "c1", 1)]);
    let (merged, _) = merge_comments(
        "",
        &format!("A note.\n{one}"),
        &format!("A note.\nAnother.\n{one}"),
    )
    .unwrap();
    let unread: Vec<String> = comments::read(&merged)
        .unread
        .into_iter()
        .map(|u| u.text)
        .collect();
    assert_eq!(unread, ["A note.", "Another."]);
    assert_eq!(comments::read(&merged).chains.len(), 1);
}

/// An older atm's comments: one chain, as it wrote them
fn older_comments() -> String {
    comments_md::write(&comments_md::CommentsFile {
        chains: vec![atm_common::review::Chain {
            id: ChainId("t1".into()),
            anchor: atm_common::review::Anchor::default(),
            comments: vec![atm_common::review::Comment {
                id: CommentId("c1".into()),
                author: ann(),
                at: at(1),
                body: "Older.".into(),
                resolved: Some(false),
                poke: false,
                replies: Vec::new(),
            }],
        }],
        unread: Vec::new(),
    })
}

#[test]
fn comments_of_two_formats_are_refused_and_an_older_base_is_no_base() {
    let current = text(&[chain("t1", "c1", 1)]);
    let older = older_comments();
    for (ours, theirs) in [(&current, &older), (&older, &current)] {
        let refused = merge_comments("", ours, theirs).unwrap_err();
        assert!(
            refused.to_string().contains("run `atm db migrate`"),
            "{refused}"
        );
    }
    // Both older: merged as an older atm merged them; one older and one empty, the same
    let (both, _) = merge_comments("", &older, "").unwrap();
    assert_eq!(comments_md::read(&both).chains.len(), 1);
    // Both converted since their base: nothing in the base is shared, so nothing reads as deleted
    let (chains, _) = merged(&[], &[chain("t1", "c1", 1)], &[chain("t2", "c2", 2)]);
    let (with_older_base, _) = merge_comments(
        &older,
        &text(&[chain("t1", "c1", 1)]),
        &text(&[chain("t2", "c2", 2)]),
    )
    .unwrap();
    assert_eq!(comments::read(&with_older_base).chains, chains);
}

/// A review of ATM-1 opened at 10:00, as `review.md` has it once `change` changed its record
fn review_md(change: impl FnOnce(&mut ReviewRecord)) -> String {
    let new = NewReview {
        title: "Title".into(),
        summary: "Summary.".into(),
        tasks: vec![TaskHandle::parse("ATM-1").unwrap()],
        author: Some(agent()),
        reviewers: vec![ann()],
        baseline: None,
        status: Status::Waiting,
        first: NewRound {
            kind: RoundKind::Working {
                base: "a1".repeat(20),
            },
            submodule: None,
            files: Vec::new(),
            patch: Patch::default(),
            by: agent(),
            note: None,
        },
    };
    let id = ReviewId("0193a1b2-0000-7000-8000-000000000abc".into());
    let (review, first) = crate::records::opening(id, &new).unwrap();
    let mut record = ReviewRecord::opened(review, first, 7, at(0)).unwrap();
    change(&mut record);
    format::write(&record).unwrap().review_md
}

/// What a merged `review.md` holds: its title, status, worker's name, referenced tasks, summary and update time
fn shown(text: &str) -> (String, String, Option<String>, Vec<String>, String, Instant) {
    let (fields, summary) = format::header_fields(text).unwrap();
    let field = |key: &str| fields.get(key).and_then(|v| v.as_str()).map(str::to_owned);
    let references = fields
        .get("references")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    (
        field("title").unwrap(),
        field("status").unwrap(),
        field("worker"),
        references,
        summary,
        format::updated_of(&fields).unwrap(),
    )
}

#[test]
fn a_header_field_is_what_one_branch_changed_and_what_both_changed_the_later_ones() {
    let base = review_md(|_| {});
    let ours = review_md(|r| {
        let data = r.data_mut();
        data.title = crate::code_review::ReviewTitle::new("Better title");
        data.status = Status::ChangesRequested;
        data.updated = at(20);
    });
    let theirs = review_md(|r| {
        let data = r.data_mut();
        data.status = Status::Approved;
        data.summary = Markdown::new("Summary, theirs.");
        data.worker = Some(Takeover {
            by: ann(),
            from: Some(agent()),
            at: at(30),
        });
        data.updated = at(30);
        if let ReviewModel::Code(code) = &mut r.review {
            code.references = vec![TaskHandle::parse("ATM-2").unwrap()];
        }
    });
    let merged = merge_review(&base, &ours, &theirs).unwrap();
    assert!(format::is_current(&merged), "{merged}");
    assert_eq!(
        shown(&merged),
        (
            "Better title".into(),
            "approved".into(),
            Some("Ann".into()),
            vec!["ATM-2".into()],
            "Summary, theirs.".into(),
            at(30)
        )
    );
    // Taken back on this branch since the base had it taken: the field gone is the change
    let taken = review_md(|r| {
        r.data_mut().worker = Some(Takeover {
            by: ann(),
            from: None,
            at: at(5),
        });
    });
    let merged = merge_review(&taken, &base, &taken).unwrap();
    assert_eq!(shown(&merged).2, None);
    // Changed on both, ours later: ours
    let earlier = review_md(|r| {
        r.data_mut().status = Status::Approved;
        r.data_mut().updated = at(10);
    });
    let merged = merge_review(&base, &ours, &earlier).unwrap();
    assert_eq!(shown(&merged).1, "changes_requested");
}

#[test]
fn a_header_with_no_base_takes_the_later_branchs_differences() {
    let ours = review_md(|r| r.data_mut().updated = at(10));
    let theirs = review_md(|r| {
        r.data_mut().title = crate::code_review::ReviewTitle::new("Theirs");
        r.data_mut().updated = at(20);
    });
    assert_eq!(
        shown(&merge_review("", &ours, &theirs).unwrap()).0,
        "Theirs"
    );
}

#[test]
fn headers_of_two_formats_or_one_that_isnt_a_header_are_refused() {
    let current = review_md(|_| {});
    let header = atm_common::review::ReviewHeader {
        id: ReviewId("0193a1b2-0000-7000-8000-000000000abc".into()),
        reference: atm_common::review::ReviewRef::numbered(7),
        number: 7,
        title: "Title".into(),
        status: Status::Waiting,
        tasks: Vec::new(),
        author: None,
        worker: None,
        reviewers: Vec::new(),
        baseline: None,
        created: at(0),
        updated: at(0),
    };
    let older = review_md::write(&header, "Summary.").unwrap();
    for (ours, theirs) in [(&current, &older), (&older, &current)] {
        let refused = merge_review("", ours, theirs).unwrap_err();
        assert!(
            refused.to_string().contains("run `atm db migrate`"),
            "{refused}"
        );
    }
    // Of this format, but a field of the wrong kind
    let broken = current.replace("number = 7", "number = \"seven\"");
    assert!(merge_review("", &current, &broken).is_err());
    assert!(merge_review("", &broken, &current).is_err());
}
