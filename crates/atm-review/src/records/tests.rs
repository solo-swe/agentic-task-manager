//! What a review's opener makes and a review record keeps, in memory: a review opened from each kind of first round, a
//! live one, rounds made and added, a comment's anchor as the page placed it taken onto the model's for each case, the
//! IDs chains and comments take, replies, edits, resolutions and anchors, and what each refuses.

use std::num::NonZeroU32;

use atm_common::review::{
    Anchor as PlacedAnchor, BlameOrigin, ChainId, CommentId, Patch, ReviewId, Side, Status,
};
use atm_common::{Actor, Error, Instant, ObjectId, ProjectPath, TaskHandle};
use atm_vcs::{LineNumber, LineOrigin};

use super::{
    baseline_at, change_data, keep_opened, new_code_review, new_live_review, place_of, record,
    reply_to, review_data, round_content, start_chain,
};
use crate::code_review::ReviewModel;
use crate::code_review::{
    Anchor, CodeReview, CodeVersion, CommentContent, CommentKind, CommentState, CommitCodeVersion,
    CommitId, DiffCodeVersion, FileVersion, Increment, LivePosition, LiveReview, Markdown,
    Resolution, ReviewIdentity, RoundContent, RoundNumber, Snippet,
};
use crate::folder::format::ReviewRecord;
use crate::memory::MemoryStore;
use crate::store::ReviewStore;

const PATCH: &str = "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1 +1 @@\n-a\n+b\n";

fn sha(c: &str) -> String {
    c.repeat(40)
}

fn object(c: &str) -> ObjectId {
    ObjectId::parse(&sha(c)).unwrap()
}

fn commit(c: &str) -> CommitId {
    CommitId::new(object(c))
}

fn at() -> Instant {
    Instant::parse("2026-12-01T10:00:00Z").unwrap()
}

fn later() -> Instant {
    Instant::parse("2026-12-02T10:00:00Z").unwrap()
}

fn hakan() -> Actor {
    Actor::from("Hakan Serce")
}

fn agent() -> Actor {
    Actor::from("claude:a")
}

/// A round of `version`, by the agent, saying what changed
fn round(version: Box<dyn CodeVersion>) -> Increment {
    Increment {
        version,
        submodule: None,
        note: Markdown::new("What changed."),
        by: agent(),
    }
}

/// The code at commit `c`
fn commit_round(c: &str) -> Box<dyn CodeVersion> {
    Box::new(CommitCodeVersion { commit: commit(c) })
}

/// [`PATCH`] stored, on commit `base` (none: on no files)
fn stored_on(base: Option<&str>) -> Box<dyn CodeVersion> {
    Box::new(DiffCodeVersion {
        base: base.map(commit),
        patch: Patch(PATCH.into()),
    })
}

/// The agent's review of T-1 for Hakan, as ID `r1`, its work starting at commit `baseline` (none: no files)
fn new_review(baseline: Option<&str>) -> CodeReview {
    let baseline = baseline.map(object);
    CodeReview::starting_at(
        ReviewIdentity::to_number(ReviewId("r1".into())),
        review_data(
            "The change",
            "What it does.",
            Status::Waiting,
            Some(agent()),
            vec![hakan()],
        ),
        vec![TaskHandle::parse("T-1").unwrap()],
        baseline_at(baseline.as_ref()),
    )
}

/// `review` opened with a first round of `version`: what its keeper is given
fn opens(review: CodeReview, version: Box<dyn CodeVersion>) -> (CodeReview, RoundContent) {
    let first = round_content(&review, &round(version)).unwrap();
    (review, first)
}

fn opened(version: Box<dyn CodeVersion>, baseline: Option<&str>) -> ReviewRecord {
    let (review, first) = opens(new_review(baseline), version);
    ReviewRecord::opened(review, first, 7, at()).unwrap()
}

/// CR-7, the agent's review of commit `b` from `a`
fn of_commit() -> ReviewRecord {
    opened(commit_round("b"), Some("a"))
}

/// The agent's live review against `a`, as ID `r2`
fn new_live() -> LiveReview {
    let mut live = new_live_review("As it is", Some(agent()), Vec::new(), object("a"));
    live.identity = ReviewIdentity::to_number(ReviewId("r2".into()));
    live
}

fn live() -> ReviewRecord {
    ReviewRecord::opened_live(new_live(), 8, at()).unwrap()
}

fn code(record: &ReviewRecord) -> &CodeReview {
    match &record.review {
        ReviewModel::Code(code) => code,
        ReviewModel::Live(_) => panic!("a live review"),
    }
}

fn path(text: &str) -> ProjectPath {
    ProjectPath::parse(text).unwrap()
}

/// The page's anchor on `file` in round `round`, its `side`, on `lines` quoting `quote`
fn placed(
    round: Option<u32>,
    file: Option<&str>,
    side: Side,
    lines: Option<(u32, u32)>,
    quote: Option<&str>,
) -> PlacedAnchor {
    PlacedAnchor {
        round,
        path: file.map(String::from),
        side,
        lines,
        quote: quote.map(String::from),
        origin: None,
    }
}

fn on_review() -> PlacedAnchor {
    placed(None, None, Side::New, None, None)
}

/// A published remark `id` by `by`
fn said(id: &str, body: &str, by: &Actor) -> CommentContent {
    CommentContent {
        id: CommentId(id.into()),
        kind: CommentKind::Remark,
        author: by.clone(),
        body: Markdown::new(body),
        state: CommentState::Published,
    }
}

/// Hakan's remark at `anchor`, a chain of its own under the review's next IDs: the remark's ID
fn remark(
    record: &mut ReviewRecord,
    anchor: &PlacedAnchor,
    body: &str,
) -> Result<CommentId, Error> {
    let place = place_of(&record.review, anchor);
    let content = said(&record.review.next_comment_id().0, body, &hakan());
    let chain = record.review.next_chain_id();
    record.add_chain(chain, place, content, at())
}

/// The review `record`'s chain `id` is in
fn chain_of(record: &ReviewRecord, id: &CommentId) -> ChainId {
    record
        .chains()
        .iter()
        .find(|c| c.comments().any(|c| &c.content.id == id))
        .unwrap()
        .id
        .clone()
}

#[test]
fn a_review_opens_numbered_and_stamped_by_its_keeper_with_its_data_tasks_and_first_round() {
    let record = of_commit();
    let identity = record.review.identity();
    assert_eq!(
        (
            identity.id.0.as_str(),
            identity.number,
            identity.reference.0.as_str()
        ),
        ("r1", 7, "CR-7")
    );
    assert_eq!(record.unread.len(), 0);
    let data = record.data();
    assert_eq!(data.title.as_str(), "The change");
    assert_eq!(data.summary.as_str(), "What it does.");
    assert_eq!(data.status, Status::Waiting);
    assert_eq!(data.author, Some(agent()));
    assert_eq!(data.worker, None);
    assert_eq!(data.reviewers, [hakan()]);
    assert_eq!((data.created, data.updated), (at(), at()));
    let code = code(&record);
    assert_eq!(code.reference().to_string(), "CR-7");
    assert_eq!(code.covers, [TaskHandle::parse("T-1").unwrap()]);
    assert_eq!(code.submodule, None);
    let first = &code.rounds()[0];
    assert_eq!(code.rounds().len(), 1);
    assert_eq!(first.content.number, RoundNumber::FIRST);
    assert_eq!(first.content.note.as_str(), "What changed.");
    assert_eq!((&first.content.by, first.at), (&agent(), at()));
    assert_eq!(record.chains().len(), 0);
}

/// A new review (ATM-1177): a fresh ID of its own, no number until its keeper gives one, the times its keeper's, no
/// round (its first is given beside it); a live one live, on its baseline, with no summary
#[test]
fn a_new_review_has_a_fresh_id_and_no_number_time_or_round_yet() {
    let new = |title: &str| {
        new_code_review(
            review_data(title, "", Status::Draft, Some(agent()), Vec::new()),
            Vec::new(),
            baseline_at(None),
        )
    };
    let (one, two) = (new("One"), new("Two"));
    assert_ne!(one.identity().id, two.identity().id);
    assert_eq!(one.identity().number, 0);
    assert_eq!(one.data.created, Instant::EPOCH);
    assert_eq!(one.rounds().len(), 0);
    assert_eq!(one.baseline().commit(), None);
    let live = new_live_review("As it is", Some(agent()), vec![hakan()], object("a"));
    assert_eq!(
        (
            live.identity.number,
            live.data.status,
            live.data.summary.as_str()
        ),
        (0, Status::Live, "")
    );
    assert_eq!(live.baseline, commit("a"));
    assert_eq!(live.data.reviewers, [hakan()]);
}

/// A review starts where its baseline says, a commit or no files, and its first round's version is kept as given: a
/// commit, or a change stored on a commit or on no files
#[test]
fn a_review_starts_at_its_baseline_and_its_first_round_is_kept_as_given() {
    // (round, baseline, the round's commit, where it is in history, a change stored)
    for (label, version, start, at_commit, point, stored) in [
        (
            "a commit",
            commit_round("b"),
            Some("a"),
            Some("b"),
            Some("b"),
            false,
        ),
        (
            "a stored change",
            stored_on(Some("a")),
            Some("a"),
            None,
            Some("a"),
            true,
        ),
        ("files", stored_on(None), None, None, None, true),
    ] {
        let named = start;
        let record = opened(version, named);
        let code = code(&record);
        assert_eq!(
            code.baseline().commit().cloned(),
            start.map(commit),
            "{label}"
        );
        let version = &code.rounds()[0].content.version;
        assert_eq!(version.commit().cloned(), at_commit.map(commit), "{label}");
        assert_eq!(
            version.history_point().cloned(),
            point.map(commit),
            "{label}"
        );
        assert_eq!(
            stored_change(&record, 1),
            stored.then(|| Patch(PATCH.into())),
            "{label}"
        );
    }
}

/// A review kept with its first round is of that round's repository: a submodule's, or the project's own
#[test]
fn a_review_kept_is_of_its_first_rounds_repository() {
    let mut store = MemoryStore::new();
    let first = Increment {
        submodule: Some(path("lib")),
        ..round(commit_round("b"))
    };
    let header = keep_opened(&mut store, new_review(Some("a")), &first).unwrap();
    let ReviewModel::Code(kept) = store.review(&header.reference).unwrap() else {
        panic!("a code review");
    };
    assert_eq!(kept.submodule, Some(path("lib")));
    let header = keep_opened(&mut store, new_review(Some("a")), &round(commit_round("b"))).unwrap();
    let ReviewModel::Code(kept) = store.review(&header.reference).unwrap() else {
        panic!("a code review");
    };
    assert_eq!(kept.submodule, None);
}

/// A review given to keep with a round or a chain of its own already, or a live one with a chain, is refused
#[test]
fn a_review_kept_with_rounds_or_chains_already_is_refused() {
    let ReviewModel::Code(kept) = of_commit().review else {
        panic!("a code review");
    };
    let (_, first) = opens(new_review(Some("a")), commit_round("c"));
    assert!(matches!(
        ReviewRecord::opened(kept, first, 1, at()),
        Err(Error::Refused(_))
    ));
    let mut talked = live();
    remark(&mut talked, &on_review(), "Hi.").unwrap();
    let ReviewModel::Live(talked) = talked.review else {
        panic!("a live review");
    };
    assert!(matches!(
        ReviewRecord::opened_live(talked, 1, at()),
        Err(Error::Refused(_))
    ));
}

/// The rounds after the first: made numbered next, in the review's repository; kept after the last, whatever number
/// they were made with (another writer's round came first), at the keeper's time
#[test]
fn a_rounds_after_the_first_are_numbered_on_in_the_reviews_repository() {
    let mut record = of_commit();
    let second = round_content(code(&record), &round(commit_round("c"))).unwrap();
    assert_eq!(second.number, RoundNumber::new(2).unwrap());
    assert_eq!(
        record.add_round(second, later()),
        Ok(RoundNumber::new(2).unwrap())
    );
    let kept = &code(&record).rounds()[1];
    assert_eq!(kept.content.version.commit(), Some(&commit("c")));
    assert_eq!(kept.at, later());
    // Made against round 2 too: kept as round 3. A round with no note has an empty one
    let mut quiet = round(commit_round("d"));
    quiet.note = Markdown::new("");
    let mut raced = round_content(code(&record), &quiet).unwrap();
    raced.number = RoundNumber::new(2).unwrap();
    assert_eq!(
        record.add_round(raced, later()),
        Ok(RoundNumber::new(3).unwrap())
    );
    assert_eq!(code(&record).rounds()[2].content.note.as_str(), "");
    // Another repository's round: refused
    let mut elsewhere = round(commit_round("e"));
    elsewhere.submodule = Some(path("lib"));
    assert!(matches!(
        round_content(code(&record), &elsewhere),
        Err(Error::Refused(_))
    ));
    // A submodule's review takes its rounds in that submodule
    let mut sub = new_review(Some("a"));
    sub.submodule = Some(path("lib"));
    assert!(round_content(&sub, &elsewhere).is_ok());
    assert!(matches!(
        round_content(&sub, &round(commit_round("f"))),
        Err(Error::Refused(_))
    ));
}

/// A live review is the working copy against its baseline: no round, no task, its baseline the one to move
#[test]
fn a_live_review_has_no_round_or_task_and_its_baseline_moves() {
    let mut record = live();
    let ReviewModel::Live(review) = &record.review else {
        panic!("live")
    };
    assert_eq!(review.identity.reference.to_string(), "CR-8");
    assert_eq!(review.baseline, commit("a"));
    assert_eq!(record.data().status, Status::Live);
    assert_eq!(record.data().summary.as_str(), "");
    assert_eq!((record.data().created, record.data().updated), (at(), at()));
    let some_round = round_content(code(&of_commit()), &round(commit_round("b"))).unwrap();
    assert!(matches!(
        record.add_round(some_round, at()),
        Err(Error::Refused(_))
    ));
    assert_eq!(stored_change(&record, 1), None);
    assert!(matches!(
        record.set_covers(vec![TaskHandle::parse("T-1").unwrap()]),
        Err(Error::Refused(_))
    ));
    assert_eq!(record.set_covers(Vec::new()), Ok(()));
    record.set_baseline(commit("c")).unwrap();
    let ReviewModel::Live(review) = &record.review else {
        panic!("live")
    };
    assert_eq!(review.baseline, commit("c"));
}

/// A review's tasks change but its baseline doesn't; its data is replaced whole, its creation kept
#[test]
fn a_reviews_tasks_and_data_change_but_its_baseline_and_creation_dont() {
    let mut record = of_commit();
    record.set_covers(Vec::new()).unwrap();
    assert_eq!(code(&record).covers, [] as [TaskHandle; 0]);
    assert!(matches!(
        record.set_baseline(commit("c")),
        Err(Error::Refused(_))
    ));
    assert_eq!(code(&record).baseline().commit(), Some(&commit("a")));
    let mut data = record.data().clone();
    data.title = crate::code_review::ReviewTitle::new("Renamed");
    data.created = later();
    record.set_data(data);
    assert_eq!(record.data().title.as_str(), "Renamed");
    assert_eq!(record.data().created, at(), "its creation kept");
}

/// A comment's anchor as the page placed it: on its blame origin, on a line by its text, on a whole file as the side's
/// commit has it (the round's, or where it starts; the commit a stored change is on), on the review
#[test]
fn a_placed_anchor_is_the_models_by_what_it_names() {
    let origin = BlameOrigin {
        commit: object("9"),
        path: path("src/a.rs"),
        line: NonZeroU32::new(4).unwrap(),
    };
    let mut with_origin = placed(
        Some(1),
        Some("src/a.rs"),
        Side::New,
        Some((40, 41)),
        Some("x\ny"),
    );
    with_origin.origin = Some(origin);
    let file = |side: Side| placed(Some(1), Some("src/a.rs"), side, None, None);
    let file_at = |c: &str| {
        Anchor::File(FileVersion {
            commit: commit(c),
            path: path("src/a.rs"),
        })
    };
    let working = || opened(stored_on(Some("a")), Some("a"));
    for (name, record, anchor, expected) in [
        ("the review", of_commit(), on_review(), Anchor::Review),
        (
            "an origin",
            of_commit(),
            with_origin,
            Anchor::Line(LineOrigin {
                commit: object("9"),
                path: path("src/a.rs"),
                line: LineNumber(4),
            }),
        ),
        (
            "lines",
            of_commit(),
            placed(
                Some(1),
                Some("src/a.rs"),
                Side::New,
                Some((40, 41)),
                Some("let a;\nlet b;"),
            ),
            Anchor::Live(LivePosition {
                path: path("src/a.rs"),
                line: LineNumber(40),
                content: "let a;".into(),
            }),
        ),
        ("a new file", of_commit(), file(Side::New), file_at("b")),
        ("an old file", of_commit(), file(Side::Old), file_at("a")),
        (
            "a stored change's file",
            working(),
            file(Side::New),
            file_at("a"),
        ),
        (
            "a file of files",
            opened(stored_on(None), None),
            file(Side::New),
            Anchor::Live(LivePosition {
                path: path("src/a.rs"),
                line: LineNumber(1),
                content: String::new(),
            }),
        ),
        (
            "a live review's file",
            live(),
            file(Side::New),
            file_at("a"),
        ),
    ] {
        assert_eq!(place_of(&record.review, &anchor).anchor, expected, "{name}");
    }
}

/// The snippet is the quoted lines, none for a quote of no lines; the round it is made in is the anchor's, else the
/// last; a chain made in a round the review hasn't is refused, adding nothing
#[test]
fn a_chain_keeps_its_lines_quote_and_the_round_it_was_made_in() {
    let mut record = of_commit();
    let second = round_content(code(&record), &round(commit_round("c"))).unwrap();
    record.add_round(second, later()).unwrap();
    let lines = placed(
        Some(2),
        Some("src/a.rs"),
        Side::New,
        Some((1, 1)),
        Some("let a;"),
    );
    let on_lines = place_of(&record.review, &lines);
    assert_eq!(on_lines.snippet, Some(Snippet::new("let a;")));
    assert_eq!(on_lines.made_in, RoundNumber::new(2).unwrap());
    let selection = placed(None, Some("src/a.rs"), Side::New, None, Some("a word"));
    let on_file = place_of(&record.review, &selection);
    assert_eq!(on_file.snippet, None);
    remark(&mut record, &lines, "On a line.").unwrap();
    let missing = placed(Some(5), None, Side::New, None, None);
    assert!(remark(&mut record, &missing, "x").is_err());
    assert_eq!(record.chains().len(), 1);
}

/// A chain is kept as given, its first comment at the keeper's time; a chain or comment ID another writer took
/// meanwhile is the next free one
#[test]
fn a_chain_is_kept_at_the_keepers_time_under_the_next_free_ids_when_its_own_are_taken() {
    let mut record = live();
    let place = place_of(&record.review, &on_review());
    let first = record
        .add_chain(
            ChainId("t1".into()),
            place.clone(),
            said("c1", "One.", &hakan()),
            later(),
        )
        .unwrap();
    let chain = &record.chains()[0];
    assert_eq!((first.0.as_str(), chain.id.0.as_str()), ("c1", "t1"));
    assert_eq!(
        (&chain.first.content.author, chain.first.at),
        (&hakan(), later())
    );
    assert_eq!(chain.resolution, None);
    let taken = record
        .add_chain(
            ChainId("t1".into()),
            place,
            said("c1", "Two.", &agent()),
            at(),
        )
        .unwrap();
    let chains: Vec<(&str, &str)> = record
        .chains()
        .iter()
        .map(|c| (c.id.0.as_str(), c.first.content.id.0.as_str()))
        .collect();
    assert_eq!(taken.0, "c2");
    assert_eq!(chains, [("t1", "c1"), ("t2", "c2")]);
    // A reply under an ID taken: the next free one
    let reply = record
        .reply(&ChainId("t1".into()), said("c1", "Three.", &agent()), at())
        .unwrap();
    assert_eq!(reply.0, "c3");
}

#[test]
fn a_reply_goes_in_its_chain_and_any_comment_is_edited() {
    let mut record = of_commit();
    let first = remark(&mut record, &on_review(), "One.").unwrap();
    let other = remark(&mut record, &on_review(), "Other.").unwrap();
    let chain = chain_of(&record, &first);
    let reply = record
        .reply(&chain, said("c3", "Done.", &agent()), later())
        .unwrap();
    let again = record
        .reply(&chain, said("c4", "Thanks.", &hakan()), later())
        .unwrap();
    let kept = &record.chains()[0];
    let replies: Vec<(&str, &str)> = kept
        .replies
        .iter()
        .map(|c| (c.content.id.0.as_str(), c.content.body.as_str()))
        .collect();
    assert_eq!(replies, [("c3", "Done."), ("c4", "Thanks.")]);
    assert_eq!(
        (&kept.replies[0].content.author, kept.replies[0].at),
        (&agent(), later())
    );
    assert_eq!(record.chains()[1].replies.len(), 0);
    let rewritten = |record: &ReviewRecord, id: &CommentId, body: &str| CommentContent {
        body: Markdown::new(body),
        ..record
            .chains()
            .iter()
            .flat_map(crate::code_review::Chain::comments)
            .find(|c| &c.content.id == id)
            .unwrap()
            .content
            .clone()
    };
    record
        .edit(rewritten(&record, &other, "Other, again."))
        .unwrap();
    record
        .edit(rewritten(&record, &again, "Thank you."))
        .unwrap();
    assert_eq!(
        record.chains()[1].first.content.body.as_str(),
        "Other, again."
    );
    assert_eq!(
        record.chains()[0].replies[1].content.body.as_str(),
        "Thank you."
    );
    assert_eq!(reply.0, "c3");
    // No such chain, no such comment
    assert!(matches!(
        record.reply(&ChainId("t9".into()), said("c9", "x", &agent()), at()),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        record.edit(said("c99", "x", &agent())),
        Err(Error::NotFound(_))
    ));
    // Removed: a reply alone, a first comment with its chain
    record.remove(&again).unwrap();
    assert_eq!(record.chains()[0].replies.len(), 1);
    record.remove(&other).unwrap();
    assert_eq!(record.chains().len(), 1);
    assert!(matches!(record.remove(&other), Err(Error::NotFound(_))));
}

#[test]
fn a_chain_is_resolved_and_opened_again_naming_its_first_comment() {
    let mut record = live();
    let first = remark(&mut record, &on_review(), "One.").unwrap();
    let chain = chain_of(&record, &first);
    assert_eq!(
        record.resolve(&chain, Some(hakan()), later()),
        Ok(first.clone())
    );
    assert_eq!(
        record.chains()[0].resolution,
        Some(Resolution {
            by: hakan(),
            at: later()
        })
    );
    record.resolve(&chain, None, later()).unwrap();
    assert_eq!(record.chains()[0].resolution, None);
    assert!(matches!(
        record.resolve(&ChainId("t9".into()), Some(hakan()), at()),
        Err(Error::NotFound(_))
    ));
}

/// ATM-1130: a chain anchored anew (to its first line's blame origin), the comment it begins named
#[test]
fn a_chain_is_anchored_anew() {
    let mut record = of_commit();
    let lines = placed(
        Some(1),
        Some("src/a.rs"),
        Side::New,
        Some((2, 2)),
        Some("b"),
    );
    let first = remark(&mut record, &lines, "On b.").unwrap();
    let origin = Anchor::Line(LineOrigin {
        commit: object("b"),
        path: path("src/a.rs"),
        line: LineNumber(2),
    });
    assert_eq!(
        record.set_anchor(&ChainId("t1".into()), origin.clone()),
        Ok(first)
    );
    assert_eq!(record.chains()[0].place.anchor, origin);
    for mut other in [live(), of_commit()] {
        assert!(matches!(
            other.set_anchor(&ChainId("t1".into()), origin.clone()),
            Err(Error::NotFound(_))
        ));
    }
}

/// The change round `number` of `record`'s review stored, as comparing its rounds reads it
fn stored_change(record: &ReviewRecord, number: u32) -> Option<Patch> {
    crate::test_support::stored_change(&record.review, number).ok()
}

/// A stored change is a round's from before rounds were commits; a commit round's is derived, and a round the review
/// hasn't has none
#[test]
fn only_a_stored_rounds_change_is_kept() {
    let mut record = opened(stored_on(Some("a")), Some("a"));
    let second = round_content(code(&record), &round(commit_round("b"))).unwrap();
    record.add_round(second, at()).unwrap();
    assert_eq!(stored_change(&record, 1), Some(Patch(PATCH.into())));
    for number in [0, 2, 3] {
        assert_eq!(stored_change(&record, number), None, "{number}");
    }
}

/// What the writers over a store make: a chain started under the review's next IDs, its text trimmed; a reply in the
/// chain holding the comment it answers; a resolved record; the data changed whole
#[test]
fn the_writers_over_a_store_make_the_next_ids_trim_and_find_the_chain() {
    let mut store = MemoryStore::new();
    let header = keep_opened(&mut store, new_review(Some("a")), &round(commit_round("b"))).unwrap();
    let read = |store: &MemoryStore| store.review(&header.reference).unwrap();
    let review = read(&store);
    let poke = start_chain(
        &mut store,
        &review,
        &on_review(),
        CommentKind::Poke,
        "Any news?\n\n",
        &hakan(),
    )
    .unwrap();
    let chain = |revision: &crate::store::ChainRevision| revision.chain.id.0.clone();
    assert_eq!(
        (poke.comment.0.as_str(), chain(&poke).as_str()),
        ("c1", "t1")
    );
    let review = read(&store);
    let first = &review.chains()[0].first.content;
    assert_eq!(
        (first.kind, first.body.as_str(), first.state),
        (CommentKind::Poke, "Any news?", CommentState::Published)
    );
    let reply = reply_to(&mut store, &review, &poke.comment, "Soon. ", &agent()).unwrap();
    assert_eq!(
        (reply.comment.0.as_str(), chain(&reply).as_str()),
        ("c2", "t1")
    );
    // A reply to a reply goes in the same chain
    let review = read(&store);
    let again = reply_to(&mut store, &review, &reply.comment, "Thanks.", &hakan()).unwrap();
    assert_eq!(chain(&again), "t1");
    let review = read(&store);
    assert!(matches!(
        reply_to(&mut store, &review, &CommentId("c9".into()), "x", &hakan()),
        Err(Error::NotFound(_))
    ));
    let recorded = record(&mut store, &review, "Decided.", &hakan()).unwrap();
    assert_eq!(chain(&recorded), "t2");
    assert_eq!(
        recorded.chain.resolution.map(|r| r.by),
        Some(hakan()),
        "resolved by who recorded it"
    );
    let review = read(&store);
    change_data(&mut store, &review, |data| data.status = Status::Approved).unwrap();
    assert_eq!(read(&store).data().status, Status::Approved);
}
