//! What every [`ReviewStore`] promises (docs/code-review-design.md §3.10), whatever holds the reviews: each store's
//! tests run these on a fresh store of theirs, so the memory store tests stand in for the folder's faithfully.

use atm_common::review::ChainId;
use atm_common::{Error, Instant, ObjectId};

use crate::code_review::{
    Anchor as ModelAnchor, ChainPlace, CodeReview, CommentContent, CommentKind, CommentState,
    CommitId, CommitPair, HistoryEdit, Increment, LineMoves, LiveReview, Markdown, ReviewData,
    ReviewModel, ReviewTitle, Rewrite, RewriteSource, RoundContent, RoundNumber,
};
use crate::model::{Actor, Anchor, Chain, CommentId, ReviewId, ReviewRef, RoundKind, Status};
use crate::records::{new_live_review, place_of, round_content};
use crate::store::{
    ChainRevision, CommentFilter, ReviewFilter, ReviewRevision, ReviewStore, ReviewVersion,
    RewriteRecording,
};
use crate::test_support::{opened, served, stored_change, stored_round};

fn agent() -> Actor {
    Actor::from("claude:0f56a916")
}

fn hakan() -> Actor {
    Actor::from("Hakan Serce")
}

/// A round's commit, as atm records it: a full ID (ATM-659: the folder store refuses anything else).
fn base() -> String {
    "a1".repeat(20)
}

/// A round of the change `patch` on [`base`], by the agent
fn round(patch: &str) -> Increment {
    stored_round(Some(&base()), patch, &agent())
}

/// A new review and its first round, by the agent, for Hakan to review
fn new_review(title: &str, status: Status, tasks: &[&str]) -> (CodeReview, Increment) {
    let mut review = opened(title, status, tasks, Some(&agent()), Some(&base()));
    review.data.summary = Markdown::new("Why and what.");
    review.data.reviewers = vec![hakan()];
    let first = Increment {
        note: Markdown::new("Why and what."),
        ..round("diff --git a/x b/x\n+one\n")
    };
    (review, first)
}

/// `new`, given to `store` to keep: the review as kept.
fn open(store: &mut dyn ReviewStore, new: &(CodeReview, Increment)) -> ReviewModel {
    let (review, first) = opening(new);
    store.create_code(review, first).unwrap()
}

/// What the store is given to keep `new`
fn opening(new: &(CodeReview, Increment)) -> (CodeReview, RoundContent) {
    let (review, first) = new.clone();
    let first = round_content(&review, &first).unwrap();
    (review, first)
}

fn new_live(reviewers: Vec<Actor>) -> LiveReview {
    new_live_review(
        "Live",
        Some(agent()),
        reviewers,
        ObjectId::parse(&base()).unwrap(),
    )
}

fn anchor() -> Anchor {
    Anchor {
        round: Some(1),
        path: Some("src/a.rs".into()),
        lines: Some((3, 4)),
        // The lines' text, as the page quotes it: what the chain is found by
        quote: Some("let shell = 0;\nlet shell = 1;".into()),
        ..Anchor::default()
    }
}

/// A published comment `id` of `kind` by `by`
fn comment(id: &str, kind: CommentKind, body: &str, by: &Actor) -> CommentContent {
    CommentContent {
        id: CommentId(id.into()),
        kind,
        author: by.clone(),
        body: Markdown::new(body),
        state: CommentState::Published,
    }
}

fn remark(id: &str, body: &str, by: &Actor) -> CommentContent {
    comment(id, CommentKind::Remark, body, by)
}

/// The chain a write of a comment left, as served
fn shown(revision: &ChainRevision) -> Chain {
    crate::wire::chain(&revision.chain, false).expect("a published comment's chain is served")
}

/// The review `id` names in `store`, as kept
fn kept(store: &dyn ReviewStore, id: &ReviewId) -> ReviewModel {
    store.review(&ReviewRef(id.0.clone())).unwrap()
}

/// `store`'s review `id`, its data changed by `change`, given back whole
fn change(
    store: &mut dyn ReviewStore,
    id: &ReviewId,
    change: impl FnOnce(&mut ReviewData),
) -> ReviewRevision {
    let mut data = kept(store, id).data().clone();
    change(&mut data);
    store.set_data(id, data).unwrap()
}

/// An empty store lists nothing and finds nothing.
pub(crate) fn an_empty_store_lists_and_finds_nothing(store: &mut dyn ReviewStore) {
    assert_eq!(store.list(&ReviewFilter::default()).unwrap(), []);
    assert!(matches!(
        served(&*store, &ReviewRef::numbered(1)),
        Err(Error::NotFound(_))
    ));
}

/// CR-520 c21: a review is read in ADR-018's model by its reference or its ID, of its kind, with its ID, number and
/// reference; none by another reference.
pub(crate) fn a_review_is_read_in_the_model_by_its_reference_or_id(store: &mut dyn ReviewStore) {
    let code = open(store, &new_review("Code", Status::Waiting, &["ATM-1"]));
    let live = store.create_live(new_live(Vec::new())).unwrap();
    let by_reference = store.review(&code.identity().reference).unwrap();
    assert_eq!(by_reference, code, "read as it was kept");
    let ReviewModel::Code(read) = &by_reference else {
        panic!("a code review: {by_reference:?}");
    };
    assert_eq!(read.data.title.as_str(), "Code");
    assert_eq!(read.rounds().len(), 1, "with its first round");
    assert_eq!(
        store
            .review(&ReviewRef(code.identity().id.0.clone()))
            .unwrap(),
        by_reference,
        "the same by its ID"
    );
    let ReviewModel::Live(read) = store.review(&live.identity().reference).unwrap() else {
        panic!("a live review");
    };
    assert_eq!(read.identity.id, live.identity().id);
    assert!(matches!(
        store.review(&ReviewRef::numbered(9)),
        Err(Error::NotFound(_))
    ));
}

/// ATM-1123: a new live review is numbered after the last, live, with its baseline, no round, task or summary; a
/// comment on it, made on no round, is kept so, and read back so.
pub(crate) fn a_new_live_review_is_kept_with_its_baseline_and_no_round(
    store: &mut dyn ReviewStore,
) {
    open(store, &new_review("Before", Status::Waiting, &[]));
    let baseline = ObjectId::parse(&base()).unwrap();
    let live = store.create_live(new_live(vec![hakan()])).unwrap();
    let header = crate::wire::header(&live);
    assert_eq!(
        (header.number, header.status, header.baseline.as_ref()),
        (2, Status::Live, Some(&baseline))
    );
    let review = served(&*store, &header.reference).unwrap();
    assert_eq!(review.header, header);
    assert_eq!(
        (
            review.header.title.as_str(),
            review.header.tasks.len(),
            review.summary.as_str(),
            review.rounds.len()
        ),
        ("Live", 0, "", 0)
    );
    assert_eq!(
        (review.header.author, review.header.reviewers),
        (Some(agent()), vec![hakan()])
    );
    let on_the_working_copy = Anchor {
        round: None,
        ..anchor()
    };
    let id = live.identity().id.clone();
    store
        .add_chain(
            &id,
            live.next_chain_id(),
            place_of(&live, &on_the_working_copy),
            remark("c1", "Here.", &hakan()),
        )
        .unwrap();
    let review = served(&*store, &header.reference).unwrap();
    assert_eq!(review.chains[0].anchor, on_the_working_copy);
    // Another baseline: kept, its version moved, its chain as it was
    let other = ObjectId::parse(&"b2".repeat(20)).unwrap();
    let moved = store
        .set_baseline(&id, CommitId::new(other.clone()))
        .unwrap();
    assert_eq!(kept(store, &id).version(), moved.version);
    assert_ne!(moved.version, live.version());
    let review = served(&*store, &header.reference).unwrap();
    assert_eq!(
        (review.header.baseline, review.chains.len()),
        (Some(other), 1)
    );
}

/// A new review is numbered after the last, keeps what it was given, and its first round with its diff.
pub(crate) fn a_new_review_is_kept_numbered_with_its_first_round(store: &mut dyn ReviewStore) {
    let first = crate::wire::header(&open(store, &new_review("One", Status::Draft, &["ATM-1"])));
    let second = crate::wire::header(&open(store, &new_review("Two", Status::Live, &[])));
    assert_eq!(
        (
            first.number,
            &first.reference,
            second.number,
            &second.reference
        ),
        (1, &ReviewRef::numbered(1), 2, &ReviewRef::numbered(2))
    );
    assert_ne!(first.id, second.id);
    let review = served(&*store, &ReviewRef::numbered(1)).unwrap();
    assert_eq!(review.header, first);
    assert_eq!(
        (
            review.header.title.as_str(),
            review.header.status,
            review.summary.as_str()
        ),
        ("One", Status::Draft, "Why and what.")
    );
    assert_eq!(
        review.header.tasks,
        ["ATM-1"].map(|t| atm_common::TaskHandle::parse(t).unwrap())
    );
    assert_eq!(review.header.author, Some(agent()));
    assert_eq!(review.header.reviewers, [hakan()]);
    assert_eq!(
        review
            .header
            .baseline
            .as_ref()
            .map(atm_common::ObjectId::as_str),
        Some(base().as_str())
    );
    assert_eq!(review.chains, Vec::<Chain>::new());
    assert_eq!(review.rounds.len(), 1);
    let round = &review.rounds[0];
    assert_eq!(
        (round.number, &round.by, &round.kind, round.note.as_deref()),
        (
            1,
            &agent(),
            &RoundKind::Working { base: base() },
            Some("Why and what.")
        )
    );
    // Its stored change, kept as given
    let kept = store.review(&first.reference).unwrap();
    assert_eq!(
        stored_change(&kept, 1).unwrap().0,
        "diff --git a/x b/x\n+one\n"
    );
    assert!(matches!(stored_change(&kept, 2), Err(Error::NotFound(_))));
    // Found by its ID as well as its reference
    assert_eq!(
        served(&*store, &ReviewRef(second.id.0.clone()))
            .unwrap()
            .header
            .title,
        "Two"
    );
}

/// A review given with rounds or chains already is no new review: refused, nothing kept.
pub(crate) fn a_new_review_with_rounds_or_chains_is_refused(store: &mut dyn ReviewStore) {
    let kept = open(store, &new_review("One", Status::Waiting, &[]));
    let ReviewModel::Code(with_round) = kept.clone() else {
        panic!("a code review");
    };
    let (_, first) = opening(&new_review("Two", Status::Waiting, &[]));
    assert!(matches!(
        store.create_code(with_round, first),
        Err(Error::Refused(_))
    ));
    let mut live = new_live(Vec::new());
    live.chains.push(crate::code_review::Chain {
        id: ChainId("t1".into()),
        place: ChainPlace {
            anchor: ModelAnchor::Review,
            made_in: RoundNumber::FIRST,
            snippet: None,
        },
        first: crate::code_review::Comment {
            content: remark("c1", "x", &hakan()),
            at: Instant::EPOCH,
        },
        replies: Vec::new(),
        resolution: None,
    });
    assert!(matches!(store.create_live(live), Err(Error::Refused(_))));
    assert_eq!(store.list(&ReviewFilter::default()).unwrap(), [kept]);
}

/// Reviews are listed newest first, by status (one or several) and by task.
pub(crate) fn reviews_are_listed_newest_first_and_filtered(store: &mut dyn ReviewStore) {
    open(store, &new_review("One", Status::Waiting, &["ATM-1"]));
    open(
        store,
        &new_review("Two", Status::Draft, &["ATM-1", "ATM-2"]),
    );
    open(store, &new_review("Three", Status::Live, &[]));
    let titles = |filter: ReviewFilter| -> Vec<String> {
        store
            .list(&filter)
            .unwrap()
            .into_iter()
            .map(|r| r.data().title.as_str().to_owned())
            .collect()
    };
    for (filter, listed) in [
        (ReviewFilter::default(), vec!["Three", "Two", "One"]),
        (
            ReviewFilter {
                statuses: vec![Status::Waiting],
                task: None,
            },
            vec!["One"],
        ),
        (
            ReviewFilter {
                statuses: vec![Status::Waiting, Status::Live],
                task: None,
            },
            vec!["Three", "One"],
        ),
        (
            ReviewFilter {
                statuses: Vec::new(),
                task: Some(atm_common::TaskHandle::parse("ATM-1").unwrap()),
            },
            vec!["Two", "One"],
        ),
        (
            ReviewFilter {
                statuses: vec![Status::Draft],
                task: Some(atm_common::TaskHandle::parse("ATM-1").unwrap()),
            },
            vec!["Two"],
        ),
        (
            ReviewFilter {
                statuses: vec![Status::Closed],
                task: None,
            },
            vec![],
        ),
        (
            ReviewFilter {
                statuses: Vec::new(),
                task: Some(atm_common::TaskHandle::parse("ATM-9").unwrap()),
            },
            vec![],
        ),
    ] {
        assert_eq!(titles(filter.clone()), listed, "{filter:?}");
    }
}

/// A review's data, tasks and rounds are changed as asked, its rounds added after the last, each with its own note or
/// none (ATM-1115).
pub(crate) fn a_reviews_header_and_rounds_are_changed_as_asked(store: &mut dyn ReviewStore) {
    let mut unknown = new_review("One", Status::Waiting, &["ATM-1"]);
    unknown.0.data.author = None;
    let id = open(store, &unknown).identity().id.clone();
    change(store, &id, |data| {
        data.status = Status::ChangesRequested;
        data.title = ReviewTitle::new("Retitled");
        data.summary = Markdown::new("New summary.");
        data.author = Some(agent());
    });
    store
        .set_covers(
            &id,
            vec![
                atm_common::TaskHandle::parse("ATM-2").unwrap(),
                atm_common::TaskHandle::parse("ATM-3").unwrap(),
            ],
        )
        .unwrap();
    let next = |store: &dyn ReviewStore, round: &Increment| {
        let ReviewModel::Code(code) = kept(store, &id) else {
            panic!("a code review");
        };
        round_content(&code, round).unwrap()
    };
    let noted = Increment {
        note: Markdown::new("Fixed c1.\n\n- the parser"),
        ..round("+two\n")
    };
    let second = next(store, &noted);
    assert_eq!(
        store
            .add_round(&id, second)
            .unwrap()
            .round
            .content
            .number
            .get(),
        2
    );
    let third = next(store, &round("+three\n"));
    assert_eq!(
        store
            .add_round(&id, third)
            .unwrap()
            .round
            .content
            .number
            .get(),
        3
    );
    let review = served(&*store, &ReviewRef::numbered(1)).unwrap();
    assert_eq!(
        review
            .rounds
            .iter()
            .map(|r| r.note.as_deref())
            .collect::<Vec<_>>(),
        [
            Some("Why and what."),
            Some("Fixed c1.\n\n- the parser"),
            None
        ]
    );
    assert_eq!(
        (
            review.header.status,
            review.header.title.as_str(),
            review.summary.as_str()
        ),
        (Status::ChangesRequested, "Retitled", "New summary.")
    );
    assert_eq!(
        review.header.tasks,
        ["ATM-2", "ATM-3"].map(|t| atm_common::TaskHandle::parse(t).unwrap())
    );
    assert_eq!(review.header.author, Some(agent()));
    assert!(review.header.updated >= review.header.created);
    assert_eq!(
        review.rounds.iter().map(|r| r.number).collect::<Vec<_>>(),
        [1, 2, 3]
    );
    assert_eq!(stored_change(&kept(store, &id), 3).unwrap().0, "+three\n");
    // An empty task list is kept as empty
    store.set_covers(&id, Vec::new()).unwrap();
    assert_eq!(
        served(&*store, &ReviewRef::numbered(1))
            .unwrap()
            .header
            .tasks,
        Vec::<atm_common::TaskHandle>::new()
    );
}

/// CR-520 c30: what a store keeps is stamped by its own clock: a review's creation and update (whatever its data
/// said), a round, a comment and a resolution, all at the store's time.
pub(crate) fn what_it_keeps_is_stamped_by_the_store(store: &mut dyn ReviewStore) {
    let (mut review, first) = opening(&new_review("One", Status::Waiting, &[]));
    let elsewhere = Instant::parse("2031-01-01T00:00:00Z").unwrap();
    review.data.created = elsewhere;
    review.data.updated = elsewhere;
    let opened = store.create_code(review, first).unwrap();
    let id = opened.identity().id.clone();
    let now = opened.data().created;
    assert_ne!(now, elsewhere, "the data's own times aren't kept");
    assert_eq!(opened.data().updated, now);
    assert_eq!(opened.rounds()[0].at, now);
    // A change to the data keeps its creation, whatever it says
    change(store, &id, |data| data.created = elsewhere);
    assert_eq!(kept(store, &id).data().created, now);
    let started = store
        .add_chain(
            &id,
            ChainId("t1".into()),
            place_of(&opened, &anchor()),
            remark("c1", "Why?", &hakan()),
        )
        .unwrap();
    store
        .resolve(&id, &shown(&started).id, Some(hakan()))
        .unwrap();
    let review = kept(store, &id);
    let chain = &review.chains()[0];
    assert_eq!(chain.first.at, now);
    assert_eq!(
        chain.resolution.as_ref().map(|r| (&r.by, r.at)),
        Some((&hakan(), now))
    );
}

/// The IDs a write names are the writer's guess from the review it read: one another writer took meanwhile is the next
/// free one instead, and the answer names the one kept. A round is always the next.
pub(crate) fn a_taken_id_is_the_next_free_one(store: &mut dyn ReviewStore) {
    let opened = open(store, &new_review("One", Status::Waiting, &[]));
    let id = opened.identity().id.clone();
    let place = || place_of(&opened, &anchor());
    // Two writers read the review with no chain, and both start t1 with c1
    let first = store
        .add_chain(
            &id,
            ChainId("t1".into()),
            place(),
            remark("c1", "One.", &hakan()),
        )
        .unwrap();
    let second = store
        .add_chain(
            &id,
            ChainId("t1".into()),
            place(),
            remark("c1", "Two.", &agent()),
        )
        .unwrap();
    assert_eq!(
        (shown(&first).id.0.as_str(), first.comment.0.as_str()),
        ("t1", "c1")
    );
    assert_eq!(
        (shown(&second).id.0.as_str(), second.comment.0.as_str()),
        ("t2", "c2")
    );
    // A reply naming a comment ID taken
    let replied = store
        .reply(&id, &shown(&first).id, remark("c2", "Because.", &agent()))
        .unwrap();
    assert_eq!(replied.comment.0, "c3");
    // A round numbered after one another writer added
    let ReviewModel::Code(code) = kept(store, &id) else {
        panic!("a code review");
    };
    let late = round_content(&code, &round("+two\n")).unwrap();
    let raced = RoundContent {
        number: RoundNumber::new(5).unwrap(),
        ..round_content(&code, &round("+three\n")).unwrap()
    };
    assert_eq!(
        store
            .add_round(&id, late)
            .unwrap()
            .round
            .content
            .number
            .get(),
        2
    );
    assert_eq!(
        store
            .add_round(&id, raced)
            .unwrap()
            .round
            .content
            .number
            .get(),
        3
    );
}

/// Chains are started, replied to, edited, resolved and listed, and a missing comment or chain isn't found.
pub(crate) fn comments_are_kept_replied_to_edited_and_resolved(store: &mut dyn ReviewStore) {
    let opened = open(store, &new_review("One", Status::Waiting, &[]));
    let id = opened.identity().id.clone();
    let asked = store
        .add_chain(
            &id,
            ChainId("t1".into()),
            place_of(&opened, &anchor()),
            remark("c1", "Why?", &hakan()),
        )
        .unwrap();
    let question = asked.comment.clone();
    let answer = store
        .reply(&id, &shown(&asked).id, remark("c2", "Because.", &agent()))
        .unwrap()
        .comment;
    let noted = store
        .add_chain(
            &id,
            ChainId("t2".into()),
            place_of(&opened, &Anchor::default()),
            remark("c3", "Overall fine.", &hakan()),
        )
        .unwrap();
    let note = noted.comment.clone();
    assert_eq!(
        (question.0.as_str(), answer.0.as_str(), note.0.as_str()),
        ("c1", "c2", "c3")
    );
    let review = ReviewRef(id.0.clone());
    let comment = |store: &dyn ReviewStore, comment: &CommentId| {
        served(store, &review).unwrap().comment_owned(comment)
    };
    let reply = comment(&*store, &answer).unwrap();
    assert_eq!(
        (reply.body.as_str(), reply.resolved, &reply.author),
        ("Because.", None, &agent())
    );
    store
        .edit_comment(&id, remark(&answer.0, "Because, edited.", &agent()))
        .unwrap();
    store
        .resolve(&id, &shown(&noted).id, Some(hakan()))
        .unwrap();
    assert_eq!(comment(&*store, &answer).unwrap().body, "Because, edited.");
    let chains = served(&*store, &review)
        .unwrap()
        .chains_by(&CommentFilter::default());
    assert_eq!(chains.len(), 2);
    assert_eq!(chains[0].anchor, anchor());
    assert_eq!(chains[0].comments[0].replies[0].id, answer);
    let open = served(&*store, &review)
        .unwrap()
        .chains_by(&CommentFilter { open_only: true });
    assert_eq!(
        open.iter().map(|c| c.id.0.as_str()).collect::<Vec<_>>(),
        ["t1"]
    );
    // Reopened
    store.resolve(&id, &shown(&noted).id, None).unwrap();
    assert_eq!(comment(&*store, &note).unwrap().resolved, Some(false));
    // What isn't there
    let missing = CommentId("c9".into());
    let no_chain = ChainId("t9".into());
    assert!(matches!(
        comment(&*store, &missing),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        store.reply(&id, &no_chain, remark("c9", "x", &agent())),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        store.edit_comment(&id, remark(&missing.0, "x", &agent())),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        store.remove_comment(&id, &missing),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        store.resolve(&id, &no_chain, Some(hakan())),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        store.set_anchor(&id, &no_chain, ModelAnchor::Review),
        Err(Error::NotFound(_))
    ));
}

/// A draft is a comment in state `Draft` (ATM-1175): kept with the review, never served; an edit publishes it, served
/// from then on; a removal takes it away, a chain's first comment with its chain.
pub(crate) fn a_draft_is_a_comment_kept_unserved_until_published(store: &mut dyn ReviewStore) {
    let opened = open(store, &new_review("One", Status::Waiting, &[]));
    let id = opened.identity().id.clone();
    let review = ReviewRef(id.0.clone());
    let draft = |id: &str, body: &str| CommentContent {
        state: CommentState::Draft,
        ..remark(id, body, &hakan())
    };
    let asked = store
        .add_chain(
            &id,
            ChainId("t1".into()),
            place_of(&opened, &anchor()),
            draft("c1", "Why?"),
        )
        .unwrap();
    assert_eq!(
        crate::wire::chain(&asked.chain, false),
        None,
        "a draft's chain isn't served"
    );
    let other = store
        .add_chain(
            &id,
            ChainId("t2".into()),
            place_of(&opened, &Anchor::default()),
            draft("c2", "Overall?"),
        )
        .unwrap();
    assert_eq!(kept(store, &id).chains().len(), 2, "kept with the review");
    let shown_chains = served(&*store, &review).unwrap();
    assert_eq!(
        shown_chains.chains_by(&CommentFilter::default()),
        Vec::new()
    );
    // Published: served
    let published = store
        .edit_comment(&id, remark("c1", "Why?", &hakan()))
        .unwrap();
    assert_eq!(shown(&published).comments[0].body, "Why?");
    // Removed: gone, its chain too
    store.remove_comment(&id, &other.comment).unwrap();
    assert_eq!(kept(store, &id).chains().len(), 1);
    // A draft reply, then removed: its chain stays
    let reply = store
        .reply(&id, &shown(&published).id, draft("c3", "Hm."))
        .unwrap();
    store.remove_comment(&id, &reply.comment).unwrap();
    let chains = kept(store, &id);
    assert_eq!(chains.chains()[0].replies.len(), 0);
}

/// `atm db convert` (ATM-1086): a review another store held is kept whole, its ID, number, times, rounds, chains and
/// drafts as they were, a live one too; the same review given again replaces it; a new review is numbered past it.
pub(crate) fn a_review_imported_is_kept_whole_and_replaces_its_own(store: &mut dyn ReviewStore) {
    let mut other = crate::memory::MemoryStore::new();
    for title in ["One", "Two"] {
        open(&mut other, &new_review(title, Status::Waiting, &[]));
    }
    let third = open(&mut other, &new_review("Three", Status::Waiting, &[]));
    let id = third.identity().id.clone();
    other
        .add_chain(
            &id,
            ChainId("t1".into()),
            place_of(&third, &anchor()),
            remark("c1", "Why?", &hakan()),
        )
        .unwrap();
    other
        .add_chain(
            &id,
            ChainId("t2".into()),
            place_of(&third, &Anchor::default()),
            CommentContent {
                state: CommentState::Draft,
                ..remark("c2", "Overall?", &hakan())
            },
        )
        .unwrap();
    // A chain with replies: a store may keep its replies only once it holds the chain
    for (comment, body) in [("c3", "Because."), ("c4", "And so.")] {
        other
            .reply(&id, &ChainId("t1".into()), remark(comment, body, &agent()))
            .unwrap();
    }
    let live = other.create_live(new_live(vec![hakan()])).unwrap();
    let held = kept(&other, &id);
    assert_eq!(store.import(held.clone()).unwrap(), held);
    assert_eq!(kept(store, &id), held, "kept whole, its draft too");
    let live_id = live.identity().id.clone();
    store.import(live.clone()).unwrap();
    assert_eq!(kept(store, &live_id), live);
    // Given again, changed: it replaces its own
    let mut data = held.data().clone();
    data.title = ReviewTitle::new("Three, renamed");
    other.set_data(&id, data).unwrap();
    let renamed = kept(&other, &id);
    store.import(renamed.clone()).unwrap();
    assert_eq!(kept(store, &id), renamed);
    assert_eq!(store.list(&ReviewFilter::default()).unwrap().len(), 2);
    // A new one is numbered past those kept
    let next = open(store, &new_review("Four", Status::Waiting, &[]));
    assert!(next.identity().number > live.identity().number);
}

/// ATM-1147: each write answers with what a read gives after it (the chain, the round, the data) and the review's
/// version, which every write moves and a read leaves as it is.
pub(crate) fn writes_answer_with_what_they_changed_and_the_version(store: &mut dyn ReviewStore) {
    let opened = open(store, &new_review("One", Status::Waiting, &[]));
    let id = opened.identity().id.clone();
    let read = |store: &dyn ReviewStore| kept(store, &opened.identity().id);
    let mut versions = vec![read(store).version()];
    assert_eq!(read(store).version(), versions[0], "a read moves nothing");
    let mut seen = |store: &dyn ReviewStore, version: ReviewVersion| {
        let now = read(store);
        assert_eq!(
            now.version(),
            version,
            "the answer's version is the review's"
        );
        assert!(!versions.contains(&version), "every write moves it");
        versions.push(version);
        now
    };
    let asked = store
        .add_chain(
            &id,
            ChainId("t1".into()),
            place_of(&opened, &anchor()),
            remark("c1", "Why?", &hakan()),
        )
        .unwrap();
    let now = seen(store, asked.version);
    assert_eq!(Some(&asked.chain), now.chain_of(&asked.comment));
    let t1 = asked.chain.id.clone();
    let replied = store
        .reply(&id, &t1, remark("c2", "Because.", &agent()))
        .unwrap();
    let now = seen(store, replied.version);
    assert_eq!(
        (&replied.chain.id, Some(&replied.chain)),
        (&t1, now.chain_of(&replied.comment))
    );
    let poked = store
        .add_chain(
            &id,
            ChainId("t2".into()),
            place_of(&opened, &Anchor::default()),
            comment("c3", CommentKind::Poke, "Ping.", &hakan()),
        )
        .unwrap();
    let now = seen(store, poked.version);
    assert_eq!(Some(&poked.chain), now.chain_of(&poked.comment));
    let edit = remark(&replied.comment.0, "Because, edited.", &agent());
    let edited = store.edit_comment(&id, edit).unwrap();
    let now = seen(store, edited.version);
    assert_eq!(
        (&edited.comment, Some(&edited.chain)),
        (&replied.comment, now.chain_of(&replied.comment))
    );
    let resolved = store.resolve(&id, &t1, Some(hakan())).unwrap();
    let now = seen(store, resolved.version);
    assert_eq!(resolved.comment, asked.comment, "the chain's first comment");
    assert_eq!(
        resolved.chain.resolution.as_ref().map(|r| &r.by),
        Some(&hakan())
    );
    assert_eq!(Some(&resolved.chain), now.chain_of(&asked.comment));
    let origin = atm_vcs::LineOrigin {
        commit: atm_common::ObjectId::parse(&base()).unwrap(),
        path: atm_common::ProjectPath::parse("a.rs").unwrap(),
        line: atm_vcs::LineNumber(1),
    };
    let anchored = store
        .set_anchor(&id, &t1, ModelAnchor::Line(origin.clone()))
        .unwrap();
    let now = seen(store, anchored.version);
    assert_eq!(anchored.chain.place.anchor, ModelAnchor::Line(origin));
    assert_eq!(Some(&anchored.chain), now.chain_of(&asked.comment));
    let ReviewModel::Code(code) = kept(store, &id) else {
        panic!("a code review");
    };
    let added = store
        .add_round(&id, round_content(&code, &round("+two\n")).unwrap())
        .unwrap();
    let now = seen(store, added.version);
    assert_eq!(Some(&added.round), now.rounds().last());
    let status = change(store, &id, |data| data.status = Status::ChangesRequested);
    assert_eq!(&status.data, seen(store, status.version).data());
    let tasks = store
        .set_covers(&id, vec![atm_common::TaskHandle::parse("ATM-2").unwrap()])
        .unwrap();
    assert_eq!(&tasks.data, seen(store, tasks.version).data());
    // Who answers it now (ATM-1155), whom from and when (ATM-1156), kept beside its author
    let take = tasks.data.taken_by(&agent(), tasks.data.updated);
    let worker = change(store, &id, |data| {
        data.author = Some(Actor::from("Someone"));
        data.worker = Some(take.clone());
    });
    assert_eq!(&worker.data, seen(store, worker.version).data());
    assert_eq!(
        (worker.data.author, worker.data.worker),
        (Some(Actor::from("Someone")), Some(take))
    );
}

/// Every method on a review the store hasn't is `NotFound`.
pub(crate) fn every_method_on_a_review_it_hasnt_is_not_found(store: &mut dyn ReviewStore) {
    let opened = open(store, &new_review("One", Status::Waiting, &[]));
    let id = ReviewId("0193a8f2-0000-7000-8000-00000000dead".into());
    let c1 = CommentId("c1".into());
    let t1 = ChainId("t1".into());
    let ReviewModel::Code(code) = &opened else {
        panic!("a code review");
    };
    let content = round_content(code, &round("")).unwrap();
    let results = [
        (
            "set_data",
            store.set_data(&id, opened.data().clone()).map(|_| ()),
        ),
        ("set_covers", store.set_covers(&id, Vec::new()).map(|_| ())),
        (
            "set_baseline",
            store
                .set_baseline(&id, CommitId::new(ObjectId::parse(&base()).unwrap()))
                .map(|_| ()),
        ),
        ("add_round", store.add_round(&id, content).map(|_| ())),
        ("review", store.review(&ReviewRef(id.0.clone())).map(|_| ())),
        (
            "add_chain",
            store
                .add_chain(
                    &id,
                    t1.clone(),
                    place_of(&opened, &Anchor::default()),
                    remark("c1", "x", &hakan()),
                )
                .map(|_| ()),
        ),
        (
            "reply",
            store
                .reply(&id, &t1, remark("c2", "x", &hakan()))
                .map(|_| ()),
        ),
        (
            "edit_comment",
            store
                .edit_comment(&id, remark(&c1.0, "x", &hakan()))
                .map(|_| ()),
        ),
        ("remove_comment", store.remove_comment(&id, &c1).map(|_| ())),
        (
            "resolve",
            store.resolve(&id, &t1, Some(hakan())).map(|_| ()),
        ),
        (
            "set_anchor",
            store.set_anchor(&id, &t1, ModelAnchor::Review).map(|_| ()),
        ),
    ];
    for (method, result) in results {
        assert!(matches!(result, Err(Error::NotFound(_))), "{method}");
    }
    // The review it has is untouched
    let review = served(&*store, &ReviewRef::numbered(1)).unwrap();
    assert_eq!((review.rounds.len(), review.chains.len()), (1, 0));
}

/// A rewrite of `old` into `new`, as the hook reports it: one pair, its lines unmoved.
fn rewrite(old: char, new: char) -> Rewrite {
    let commit = |c: char| CommitId::new(ObjectId::parse(&c.to_string().repeat(40)).unwrap());
    Rewrite {
        source: RewriteSource::Hook {
            edit: HistoryEdit::Rebase,
        },
        pairs: vec![CommitPair {
            old: commit(old),
            new: Some(commit(new)),
            line_moves: LineMoves::default(),
        }],
    }
}

pub(crate) fn rewrites_are_recorded_once_by_name_and_listed_by_it(store: &mut dyn ReviewStore) {
    assert_eq!(store.rewrites().unwrap(), Vec::new());
    let (later, earlier) = (rewrite('b', 'c'), rewrite('a', 'b'));
    assert_eq!(
        store.record_rewrite(&later).unwrap(),
        RewriteRecording::Recorded
    );
    assert_eq!(
        store.record_rewrite(&earlier).unwrap(),
        RewriteRecording::Recorded
    );
    assert_eq!(store.rewrites().unwrap(), [earlier.clone(), later.clone()]);
    // One of a name already recorded (a comparison after the hook) is kept as the first was
    let mut again = earlier.clone();
    again.source = RewriteSource::Hook {
        edit: HistoryEdit::Amend,
    };
    assert_eq!(
        store.record_rewrite(&again).unwrap(),
        RewriteRecording::AlreadyRecorded
    );
    assert_eq!(store.rewrites().unwrap(), [earlier, later]);
}
