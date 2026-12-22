//! What every [`ReviewStore`] promises (docs/code-review-design.md §3.10), whatever holds the reviews: each store's
//! tests run these on a fresh store of theirs, so the memory store tests stand in for the folder's faithfully.

use atm_common::{Error, ObjectId};

use crate::code_review::{
    CommitId, CommitPair, HistoryEdit, LineMoves, ReviewModel, Rewrite, RewriteSource,
};
use crate::model::{
    Actor, Anchor, Chain, CommentId, Patch, ReviewId, ReviewRef, RoundKind, Status,
};
use crate::rounds::RoundDiffs;
use crate::store::{
    CommentFilter, NewLiveReview, NewReview, NewRound, ReviewFilter, ReviewStore, ReviewVersion,
    RewriteRecording,
};
use crate::test_support::served;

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

fn round(patch: &str) -> NewRound {
    NewRound {
        kind: RoundKind::Working { base: base() },
        submodule: None,
        files: Vec::new(),
        patch: Patch(patch.into()),
        by: agent(),
        note: None,
    }
}

fn new_review(title: &str, status: Status, tasks: &[&str]) -> NewReview {
    NewReview {
        title: title.into(),
        summary: "Why and what.".into(),
        tasks: tasks
            .iter()
            .map(|t| atm_common::TaskHandle::parse(t).unwrap())
            .collect(),
        author: Some(agent()),
        reviewers: vec![hakan()],
        baseline: Some(atm_common::ObjectId::parse(&base()).unwrap()),
        status,
        first: NewRound {
            note: Some("Why and what.".into()),
            ..round("diff --git a/x b/x\n+one\n")
        },
    }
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
    let code = store
        .create_review(new_review("Code", Status::Waiting, &["ATM-1"]))
        .unwrap();
    let live = store
        .create_live_review(NewLiveReview {
            title: "Live".into(),
            author: Some(agent()),
            reviewers: Vec::new(),
            baseline: ObjectId::parse(&base()).unwrap(),
        })
        .unwrap();
    let by_reference = store.review(&code.reference).unwrap();
    let ReviewModel::Code(read) = &by_reference else {
        panic!("a code review: {by_reference:?}");
    };
    assert_eq!(
        (
            &read.identity().id,
            read.identity().number,
            read.reference()
        ),
        (&code.id, code.number, &code.reference)
    );
    assert_eq!(read.data.title.as_str(), "Code");
    assert_eq!(read.rounds().len(), 1, "with its first round");
    assert_eq!(
        store.review(&ReviewRef(code.id.0.clone())).unwrap(),
        by_reference,
        "the same by its ID"
    );
    let ReviewModel::Live(read) = store.review(&live.reference).unwrap() else {
        panic!("a live review");
    };
    assert_eq!(read.identity.id, live.id);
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
    store
        .create_review(new_review("Before", Status::Waiting, &[]))
        .unwrap();
    let baseline = ObjectId::parse(&base()).unwrap();
    let live = store
        .create_live_review(NewLiveReview {
            title: "Live".into(),
            author: Some(agent()),
            reviewers: vec![hakan()],
            baseline: baseline.clone(),
        })
        .unwrap();
    assert_eq!(
        (live.number, live.status, live.baseline.as_ref()),
        (2, Status::Live, Some(&baseline))
    );
    let review = served(&*store, &live.reference).unwrap();
    assert_eq!(review.header, live);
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
    store
        .add_comment(&live.id, on_the_working_copy.clone(), "Here.", &hakan())
        .unwrap();
    let review = served(&*store, &live.reference).unwrap();
    assert_eq!(review.chains[0].anchor, on_the_working_copy);
    // Another baseline: kept, its version moved, its chain as it was
    let other = ObjectId::parse(&"b2".repeat(20)).unwrap();
    let moved = store.set_baseline(&live.id, &other).unwrap();
    assert_eq!(moved.header.baseline.as_ref(), Some(&other));
    assert_ne!(moved.version, review.version());
    let review = served(&*store, &live.reference).unwrap();
    assert_eq!(
        (review.header.baseline, review.chains.len()),
        (Some(other), 1)
    );
}

/// A new review is numbered after the last, keeps what it was given, and its first round with its diff.
pub(crate) fn a_new_review_is_kept_numbered_with_its_first_round(store: &mut dyn ReviewStore) {
    let first = store
        .create_review(new_review("One", Status::Draft, &["ATM-1"]))
        .unwrap();
    let second = store
        .create_review(new_review("Two", Status::Live, &[]))
        .unwrap();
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
    assert_eq!(kept.diff_of(1).unwrap().0, "diff --git a/x b/x\n+one\n");
    assert!(matches!(kept.diff_of(2), Err(Error::NotFound(_))));
    // Found by its ID as well as its reference
    assert_eq!(
        served(&*store, &ReviewRef(second.id.0.clone()))
            .unwrap()
            .header
            .title,
        "Two"
    );
}

/// Reviews are listed newest first, by status (one or several) and by task.
pub(crate) fn reviews_are_listed_newest_first_and_filtered(store: &mut dyn ReviewStore) {
    store
        .create_review(new_review("One", Status::Waiting, &["ATM-1"]))
        .unwrap();
    store
        .create_review(new_review("Two", Status::Draft, &["ATM-1", "ATM-2"]))
        .unwrap();
    store
        .create_review(new_review("Three", Status::Live, &[]))
        .unwrap();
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

/// A review's header and summary are changed as asked, and its rounds added after the last, each with its own note or
/// none (ATM-1115), the summary left as it was.
pub(crate) fn a_reviews_header_and_rounds_are_changed_as_asked(store: &mut dyn ReviewStore) {
    let mut unknown = new_review("One", Status::Waiting, &["ATM-1"]);
    unknown.author = None;
    let id = store.create_review(unknown).unwrap().id;
    store
        .set_status(&id, Status::ChangesRequested, &hakan())
        .unwrap();
    store.edit_summary(&id, "Retitled", "New summary.").unwrap();
    store
        .set_tasks(
            &id,
            vec![
                atm_common::TaskHandle::parse("ATM-2").unwrap(),
                atm_common::TaskHandle::parse("ATM-3").unwrap(),
            ],
        )
        .unwrap();
    store.set_author(&id, &agent()).unwrap();
    let noted = NewRound {
        note: Some("Fixed c1.\n\n- the parser".into()),
        ..round("+two\n")
    };
    assert_eq!(store.add_round(&id, noted).unwrap().round.number, 2);
    assert_eq!(
        store
            .add_round(&id, round("+three\n"))
            .unwrap()
            .round
            .number,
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
    assert_eq!(
        store
            .review(&ReviewRef(id.0.clone()))
            .unwrap()
            .diff_of(3)
            .unwrap()
            .0,
        "+three\n"
    );
    // An empty task list is kept as empty
    store.set_tasks(&id, Vec::new()).unwrap();
    assert_eq!(
        served(&*store, &ReviewRef::numbered(1))
            .unwrap()
            .header
            .tasks,
        Vec::<atm_common::TaskHandle>::new()
    );
}

/// Chains are started, replied to, edited, resolved and listed, and a missing comment isn't found.
pub(crate) fn comments_are_kept_replied_to_edited_and_resolved(store: &mut dyn ReviewStore) {
    let id = store
        .create_review(new_review("One", Status::Waiting, &[]))
        .unwrap()
        .id;
    let question = store
        .add_comment(&id, anchor(), "Why?", &hakan())
        .unwrap()
        .comment;
    let answer = store
        .reply(&id, &question, "Because.", &agent())
        .unwrap()
        .comment;
    let note = store
        .add_comment(&id, Anchor::default(), "Overall fine.", &hakan())
        .unwrap()
        .comment;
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
        .edit_comment(&id, &answer, "Because, edited.")
        .unwrap();
    store.resolve(&id, &note, true, &hakan()).unwrap();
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
    store.resolve(&id, &note, false, &hakan()).unwrap();
    assert_eq!(comment(&*store, &note).unwrap().resolved, Some(false));
    // What isn't there, or isn't a top-level comment
    let missing = CommentId("c9".into());
    assert!(matches!(
        comment(&*store, &missing),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        store.reply(&id, &missing, "x", &agent()),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        store.edit_comment(&id, &missing, "x"),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        store.resolve(&id, &answer, true, &hakan()),
        Err(Error::NotFound(_))
    ));
}

/// ATM-1147: each write answers with what a read gives after it (the chain, the round, the header) and the review's
/// version, which every write moves and a read leaves as it is.
pub(crate) fn writes_answer_with_what_they_changed_and_the_version(store: &mut dyn ReviewStore) {
    let id = store
        .create_review(new_review("One", Status::Waiting, &[]))
        .unwrap()
        .id;
    let read = |store: &dyn ReviewStore| served(store, &ReviewRef::numbered(1)).unwrap();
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
    let asked = store.add_comment(&id, anchor(), "Why?", &hakan()).unwrap();
    let now = seen(store, asked.version);
    assert_eq!(Some(&asked.chain), now.chain_of(&asked.comment));
    let replied = store
        .reply(&id, &asked.comment, "Because.", &agent())
        .unwrap();
    let now = seen(store, replied.version);
    assert_eq!(
        (replied.chain.id.clone(), Some(&replied.chain)),
        (asked.chain.id.clone(), now.chain_of(&replied.comment))
    );
    let poked = store
        .add_poke(&id, Anchor::default(), "Ping.", &hakan())
        .unwrap();
    let now = seen(store, poked.version);
    assert_eq!(Some(&poked.chain), now.chain_of(&poked.comment));
    let edited = store
        .edit_comment(&id, &replied.comment, "Because, edited.")
        .unwrap();
    let now = seen(store, edited.version);
    assert_eq!(
        (&edited.comment, Some(&edited.chain)),
        (&replied.comment, now.chain_of(&replied.comment))
    );
    let resolved = store.resolve(&id, &asked.comment, true, &hakan()).unwrap();
    let now = seen(store, resolved.version);
    assert_eq!(resolved.chain.comments[0].resolved, Some(true));
    assert_eq!(Some(&resolved.chain), now.chain_of(&asked.comment));
    let origin = atm_common::review::BlameOrigin {
        commit: atm_common::ObjectId::parse(&base()).unwrap(),
        path: atm_common::ProjectPath::parse("a.rs").unwrap(),
        line: std::num::NonZeroU32::MIN,
    };
    let anchored = store
        .set_origin(&id, &asked.chain.id, origin.clone())
        .unwrap();
    let now = seen(store, anchored.version);
    assert_eq!(anchored.chain.anchor.origin, Some(origin));
    assert_eq!(Some(&anchored.chain), now.chain_of(&asked.comment));
    let added = store.add_round(&id, round("+two\n")).unwrap();
    let now = seen(store, added.version);
    assert_eq!(Some(&added.round), now.rounds.last());
    let status = store
        .set_status(&id, Status::ChangesRequested, &hakan())
        .unwrap();
    assert_eq!(status.header, seen(store, status.version).header);
    let summary = store.edit_summary(&id, "Retitled", "New.").unwrap();
    assert_eq!(summary.header, seen(store, summary.version).header);
    let tasks = store
        .set_tasks(&id, vec![atm_common::TaskHandle::parse("ATM-2").unwrap()])
        .unwrap();
    assert_eq!(tasks.header, seen(store, tasks.version).header);
    let author = store.set_author(&id, &Actor::from("Someone")).unwrap();
    assert_eq!(author.header, seen(store, author.version).header);
    // Who answers it now (ATM-1155), whom from and when (ATM-1156), kept beside its author
    let take = author.header.taken_by(&agent(), author.header.updated);
    let worker = store.take_over(&id, &take).unwrap();
    assert_eq!(worker.header, seen(store, worker.version).header);
    assert_eq!(
        (worker.header.author, worker.header.worker),
        (Some(Actor::from("Someone")), Some(take))
    );
}

/// Every method on a review the store hasn't is `NotFound`.
pub(crate) fn every_method_on_a_review_it_hasnt_is_not_found(store: &mut dyn ReviewStore) {
    store
        .create_review(new_review("One", Status::Waiting, &[]))
        .unwrap();
    let id = ReviewId("0193a8f2-0000-7000-8000-00000000dead".into());
    let c1 = CommentId("c1".into());
    let results = [
        (
            "set_status",
            store.set_status(&id, Status::Waiting, &hakan()).map(|_| ()),
        ),
        (
            "edit_summary",
            store.edit_summary(&id, "t", "s").map(|_| ()),
        ),
        ("set_tasks", store.set_tasks(&id, Vec::new()).map(|_| ())),
        ("set_author", store.set_author(&id, &agent()).map(|_| ())),
        (
            "take_over",
            store
                .take_over(
                    &id,
                    &crate::model::Takeover {
                        by: agent(),
                        from: None,
                        at: atm_common::Instant::EPOCH,
                    },
                )
                .map(|_| ()),
        ),
        ("add_round", store.add_round(&id, round("")).map(|_| ())),
        ("review", store.review(&ReviewRef(id.0.clone())).map(|_| ())),
        (
            "add_comment",
            store
                .add_comment(&id, Anchor::default(), "x", &hakan())
                .map(|_| ()),
        ),
        ("reply", store.reply(&id, &c1, "x", &hakan()).map(|_| ())),
        (
            "edit_comment",
            store.edit_comment(&id, &c1, "x").map(|_| ()),
        ),
        (
            "resolve",
            store.resolve(&id, &c1, true, &hakan()).map(|_| ()),
        ),
        (
            "set_origin",
            store
                .set_origin(
                    &id,
                    &atm_common::review::ChainId("t1".into()),
                    atm_common::review::BlameOrigin {
                        commit: atm_common::ObjectId::parse(&base()).unwrap(),
                        path: atm_common::ProjectPath::parse("a.rs").unwrap(),
                        line: std::num::NonZeroU32::MIN,
                    },
                )
                .map(|_| ()),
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
