//! Rounds and live reviews: whose rounds are, the author a first round makes, what a round does to the status; a live
//! review's opening, with no round, and what it takes.

use super::*;

#[test]
fn a_review_without_an_author_yet_takes_the_first_rounds_maker_never_a_reviewer() {
    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    // An open review nobody's change yet
    let mut open = new_review(Status::Waiting);
    open.data.author = None;
    reviews.create(open, &round(&agent())).unwrap();
    // Hakan reviews it: his round would make him the change's author, so it is refused
    assert!(reviews.add_round(&cr(1), &round(&hakan())).is_err());
    // The agent adds a round: it becomes the author, and Hakan, a reviewer, decides
    reviews.add_round(&cr(1), &round(&agent())).unwrap();
    let review = reviews.store().review(&cr(1)).unwrap();
    let data = review.data();
    assert_eq!(data.author, Some(agent()));
    assert_eq!(data.status, Status::Waiting);
    assert!(decides(data, &hakan()) && !decides(data, &agent()));
}

/// ATM-1155: once its task is taken, the review answers to its worker: the worker adds its rounds, asks for it and
/// changes its summary, and the session that opened it no longer may; the author stays, and neither decides
#[test]
fn a_taken_review_answers_to_its_worker_not_the_session_that_opened_it() {
    let next = Actor::from("claude:310896f7");
    let mut store = MemoryStore::new();
    let header =
        crate::records::keep_opened(&mut store, new_review(Status::Draft), &round(&agent()))
            .unwrap();
    let review = store.review(&header.reference).unwrap();
    crate::records::change_data(&mut store, &review, |data| {
        data.worker = Some(header.taken_by(&next, header.updated));
    })
    .unwrap();
    let mut reviews = Reviews::new(&mut store);
    let refused = reviews.ask_for_review(&cr(1), &agent()).unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("only CR-1's worker asks for its review"),
        "{refused}"
    );
    reviews.ask_for_review(&cr(1), &next).unwrap();
    let refused = reviews.add_round(&cr(1), &round(&agent())).unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("only CR-1's worker adds its rounds"),
        "{refused}"
    );
    reviews.add_round(&cr(1), &round(&next)).unwrap();
    assert!(
        reviews
            .edit_summary(&cr(1), "Its summary, from the worker.", &agent())
            .is_err()
    );
    reviews
        .edit_summary(&cr(1), "Its summary, from the worker.", &next)
        .unwrap();
    let header = served(reviews.store(), &cr(1)).unwrap().header;
    assert_eq!(
        (header.author.as_ref(), header.worker()),
        (Some(&agent()), Some(&next))
    );
}

/// ATM-1155: with no reviewer named, anyone decides but the author and the worker; with no worker, its author answers it
#[test]
fn neither_its_author_nor_its_worker_decides_and_with_no_worker_its_author_answers() {
    let next = Actor::from("claude:310896f7");
    let mut store = MemoryStore::new();
    let opened =
        crate::records::keep_opened(&mut store, new_review(Status::Waiting), &round(&agent()))
            .unwrap();
    let mut header = store.review(&cr(1)).unwrap().data().clone();
    header.reviewers = Vec::new();
    assert!(rules::answers(&header, &agent()) && !rules::answers(&header, &next));
    header.worker = Some(opened.taken_by(&next, opened.updated));
    assert!(rules::answers(&header, &next) && !rules::answers(&header, &agent()));
    assert!(!decides(&header, &agent()) && !decides(&header, &next));
    assert!(decides(&header, &hakan()));
}

/// ATM-1123: a live review is the working copy against its baseline, opened with no round; it never takes one, is never
/// sent back or approved, and is commented on, on no round, and closed
#[test]
fn a_live_review_opens_with_no_round_takes_none_and_is_commented_on_and_closed() {
    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    let live = reviews.create_live(new_live()).unwrap();
    assert_eq!((live.status, live.number), (Status::Live, 1));
    assert!(
        served(reviews.store(), &cr(1)).unwrap().rounds.is_empty(),
        "opened with no round"
    );
    // No round, from its author or anyone
    for by in [agent(), hakan()] {
        assert!(is_not_now(
            &reviews.add_round(&cr(1), &round(&by)).map(|_| ())
        ));
    }
    // Never sent back nor approved
    for verdict in [Verdict::RequestChanges, Verdict::Approve] {
        assert!(
            reviews
                .submit(&cr(1), verdict, None, None, &hakan())
                .is_err(),
            "{verdict:?}"
        );
    }
    // A comment on its working copy is made on no round; one naming a round is refused
    let working = Anchor {
        round: None,
        ..on("a.rs", 1)
    };
    reviews
        .comment(&cr(1), &working.clone(), "Here.", &hakan())
        .unwrap();
    let refused = reviews
        .comment(&cr(1), &on("a.rs", 1), "On round 1.", &hakan())
        .unwrap_err();
    assert!(
        refused.to_string().contains("CR-1 has no round 1"),
        "{refused}"
    );
    // A poke and a reason are on the review as a whole, on no round either
    reviews.poke(&cr(1), "Still there?", &hakan()).unwrap();
    reviews.close(&cr(1), "Seen enough.", &hakan()).unwrap();
    let review = served(reviews.store(), &cr(1)).unwrap();
    assert_eq!(review.header.status, Status::Closed);
    assert_eq!(review.chains[0].anchor, working);
    assert!(review.chains[1..].iter().all(|c| c.anchor.round.is_none()));
    assert_eq!(review.chains.len(), 3);
}

/// ATM-1123: a live review's baseline is changed by its author or a reviewer, nobody else, and only while it is live;
/// a review of commits has none to change
#[test]
fn a_live_reviews_baseline_is_changed_by_its_author_or_reviewer_while_it_is_live() {
    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    reviews.create_live(new_live()).unwrap();
    let commit = |c: &str| atm_common::ObjectId::parse(&c.repeat(20)).unwrap();
    for (by, to) in [(hakan(), "b2"), (agent(), "c3")] {
        reviews.set_baseline(&cr(1), &commit(to), &by).unwrap();
        let header = served(reviews.store(), &cr(1)).unwrap().header;
        assert_eq!(header.baseline, Some(commit(to)));
    }
    let stranger = Actor::from("Ana");
    assert!(is_refused(&reviews.set_baseline(
        &cr(1),
        &commit("d4"),
        &stranger
    )));
    reviews.close(&cr(1), "", &hakan()).unwrap();
    assert!(is_not_now(&reviews.set_baseline(
        &cr(1),
        &commit("d4"),
        &hakan()
    )));
    reviews
        .create(new_review(Status::Waiting), &round(&agent()))
        .unwrap();
    assert!(is_not_now(&reviews.set_baseline(
        &cr(2),
        &commit("d4"),
        &hakan()
    )));
    let header = served(reviews.store(), &cr(1)).unwrap().header;
    assert_eq!(
        header.baseline,
        Some(commit("c3")),
        "nothing refused is kept"
    );
}

/// ATM-1123: a live review's title is needed, as any review's; a code review's comment on no round is refused
#[test]
fn a_live_review_needs_a_title_and_a_code_reviews_comment_a_round() {
    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    let mut untitled = new_live();
    untitled.data.title = crate::code_review::ReviewTitle::new("  ");
    assert!(matches!(
        reviews.create_live(untitled),
        Err(Error::Invalid(_))
    ));
    reviews
        .create(new_review(Status::Waiting), &round(&agent()))
        .unwrap();
    let refused = reviews
        .comment(
            &cr(1),
            &Anchor {
                round: None,
                ..on("a.rs", 1)
            },
            "Where?",
            &hakan(),
        )
        .unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("a comment on CR-1 is made on one of its rounds"),
        "{refused}"
    );
}

#[test]
fn a_round_reopens_a_review_sent_back_and_leaves_a_draft_or_open_one_as_it_is() {
    for (before, after) in [
        (Status::Draft, Status::Draft),
        (Status::Waiting, Status::Waiting),
        (Status::ChangesRequested, Status::Waiting),
    ] {
        let mut store = MemoryStore::new();
        let reference = at(&mut store, before);
        assert_eq!(
            Reviews::new(&mut store)
                .add_round(&reference, &round(&agent()))
                .unwrap()
                .round
                .content
                .number
                .get(),
            2,
            "{before:?}"
        );
        assert_eq!(
            served(&store, &reference).unwrap().header.status,
            after,
            "{before:?}"
        );
    }
}

#[test]
fn a_round_is_its_authors_and_someone_elses_is_refused_and_not_kept() {
    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    reviews
        .create(new_review(Status::Waiting), &round(&agent()))
        .unwrap();
    for by in [hakan(), someone()] {
        assert!(
            is_refused(&reviews.add_round(&cr(1), &round(&by))),
            "{by:?}"
        );
    }
    assert_eq!(served(reviews.store(), &cr(1)).unwrap().rounds.len(), 1);
}

#[test]
fn a_review_without_an_author_yet_and_no_reviewers_takes_anyones_round_as_theirs() {
    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    let mut open = new_review(Status::Waiting);
    open.data.author = None;
    open.data.reviewers.clear();
    reviews.create(open, &round(&agent())).unwrap();
    reviews.add_round(&cr(1), &round(&someone())).unwrap();
    let header = served(reviews.store(), &cr(1)).unwrap().header;
    assert_eq!(header.author, Some(someone()));
    // And from then on its rounds are theirs only
    assert!(is_refused(&reviews.add_round(&cr(1), &round(&agent()))));
}
