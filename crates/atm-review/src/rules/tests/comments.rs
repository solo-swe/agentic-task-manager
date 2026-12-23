//! Comments, replies and pokes: where a comment may be, who edits and resolves it, in every status.

use super::*;

#[test]
fn a_comments_author_resolves_their_own_and_edits_only_their_own() {
    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    reviews.create(&new_review(Status::Waiting)).unwrap();
    let note = reviews
        .comment(&cr(1), &on("a.rs", 1), "A note for the reviewer.", &agent())
        .unwrap()
        .comment;
    reviews.resolve(&cr(1), &note, true, &agent()).unwrap();
    assert!(reviews.edit(&cr(1), &note, "changed", &hakan()).is_err());
    reviews.edit(&cr(1), &note, "Changed.", &agent()).unwrap();
    assert_eq!(
        served(reviews.store(), &cr(1))
            .unwrap()
            .comment(&note)
            .unwrap()
            .body,
        "Changed."
    );
}

/// ATM-1175: a draft is a comment in the Draft state: its author's alone, edited, published or removed by them only;
/// a reply answers a published comment, never a draft
#[test]
fn a_draft_is_its_authors_to_edit_publish_or_remove() {
    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    reviews.create(&new_review(Status::Waiting)).unwrap();
    let draft = reviews
        .draft_comment(&cr(1), &on("a.rs", 1), "Why?", &hakan())
        .unwrap()
        .comment;
    assert_eq!(served(reviews.store(), &cr(1)).unwrap().chains.len(), 0);
    assert!(
        reviews
            .draft_comment(&cr(1), &on("a.rs", 1), " ", &hakan())
            .is_err()
    );
    // Another's draft: not theirs to answer, edit, publish or remove
    assert!(matches!(
        reviews.reply(&cr(1), &draft, "Because.", &agent()),
        Err(Error::NotFound(_))
    ));
    assert!(
        reviews
            .draft_reply(&cr(1), &draft, "Hm.", &hakan())
            .is_err()
    );
    assert!(reviews.edit(&cr(1), &draft, "x", &agent()).is_err());
    assert!(reviews.publish(&cr(1), &draft, &agent()).is_err());
    assert!(reviews.remove_draft(&cr(1), &draft, &agent()).is_err());
    // Theirs: edited, then published, then no draft to remove
    reviews
        .edit(&cr(1), &draft, "Why, really?", &hakan())
        .unwrap();
    let shown = reviews.publish(&cr(1), &draft, &hakan()).unwrap();
    let first = &shown.chain.first.content;
    assert_eq!(
        (first.body.as_str(), first.state),
        ("Why, really?", crate::code_review::CommentState::Published)
    );
    assert!(reviews.publish(&cr(1), &draft, &hakan()).is_err());
    assert!(reviews.remove_draft(&cr(1), &draft, &hakan()).is_err());
    // A draft reply, removed
    let reply = reviews
        .draft_reply(&cr(1), &draft, "More.", &hakan())
        .unwrap()
        .comment;
    assert_eq!(shown_comments(&reviews), 1);
    reviews.remove_draft(&cr(1), &reply, &hakan()).unwrap();
    assert!(reviews.publish(&cr(1), &reply, &hakan()).is_err());
}

/// The comments CR-1 shows everyone
fn shown_comments<S: ReviewStore + ?Sized>(reviews: &Reviews<'_, S>) -> usize {
    served(reviews.store(), &cr(1)).unwrap().comments().count()
}

#[test]
fn a_comment_needs_text_and_a_round_the_review_has() {
    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    reviews.create(&new_review(Status::Waiting)).unwrap();
    assert!(
        reviews
            .comment(&cr(1), &on("a.rs", 2), "no round 2", &hakan())
            .is_err()
    );
    assert!(
        reviews
            .comment(&cr(1), &on("a.rs", 1), " ", &hakan())
            .is_err()
    );
}

/// ATM-611: a poke is about the whole review, on its latest round, never open, and no obstacle to an approval; an
/// ended review is poked too (ATM-1111)
#[test]
fn a_poke_is_a_review_level_nudge_never_open_and_never_in_the_way_of_an_approval() {
    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    reviews.create(&new_review(Status::Waiting)).unwrap();
    let poke = reviews
        .poke(&cr(1), "Where are we?", &hakan())
        .unwrap()
        .comment;
    // An empty message is a poke too
    reviews.poke(&cr(1), "", &hakan()).unwrap();
    let review = served(reviews.store(), &cr(1)).unwrap();
    let chain = &review.chains[0];
    assert_eq!(
        (chain.anchor.round, chain.anchor.path.clone()),
        (Some(1), None)
    );
    let c = &chain.comments[0];
    assert_eq!((c.id.clone(), c.poke, c.resolved), (poke, true, None));
    assert_eq!(review.open_comments().count(), 0, "a poke is never open");
    reviews
        .submit(&cr(1), Verdict::Approve, None, None, &hakan())
        .unwrap();
    reviews.poke(&cr(1), "Again?", &hakan()).unwrap();
    let review = served(reviews.store(), &cr(1)).unwrap();
    assert_eq!(review.header.status, Status::Approved);
}

#[test]
/// ATM-658: comments.md's heading carries the path, so it has no control character; on a round that ends at no commit
/// (files as they are, here), it is one of the round's files
fn a_comment_is_on_one_of_its_rounds_files_whose_path_has_no_control_character() {
    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    let mut first = round(&agent());
    first.kind = RoundKind::Files;
    let mut files = first.files.clone();
    files.push(FileChange {
        path: "src/new.rs".into(),
        status: FileStatus::Renamed {
            from: "src/old.rs".into(),
        },
        binary: false,
    });
    let first = with_files(first, files);
    reviews
        .create(&NewReview {
            first,
            ..new_review(Status::Waiting)
        })
        .unwrap();
    // One of its files, a renamed one by either path, or the review as a whole
    for path in ["a.rs", "src/new.rs", "src/old.rs"] {
        reviews
            .comment(&cr(1), &on(path, 1), "Fine.", &hakan())
            .unwrap();
    }
    let whole = Anchor {
        round: Some(1),
        ..Anchor::default()
    };
    reviews
        .comment(&cr(1), &whole, "Overall fine.", &hakan())
        .unwrap();
    // A file the round doesn't have, and one whose path would add lines to comments.md
    for (path, says) in [
        ("b.rs", "b.rs isn't one of the files round 1 shows in CR-1"),
        ("a.rs\n## (the review) · round 1 · t9", "control character"),
        ("a.rs\r", "control character"),
        ("a\tb.rs", "control character"),
    ] {
        match reviews.comment(&cr(1), &on(path, 1), "Hm.", &hakan()) {
            Err(Error::Invalid(message)) => {
                assert!(message.contains(says), "{path:?}: {message}");
            }
            other => panic!("{path:?}: {other:?}"),
        }
    }
    assert_eq!(served(reviews.store(), &cr(1)).unwrap().chains.len(), 4);
    // ATM-670: lines run forwards from line 1; one line, or a range, is fine
    for (lines, ok) in [
        ((5, 3), false),
        ((0, 2), false),
        ((0, 0), false),
        ((3, 3), true),
        ((3, 5), true),
    ] {
        let anchor = Anchor {
            lines: Some(lines),
            ..on("a.rs", 1)
        };
        let result = reviews.comment(&cr(1), &anchor, "Lines.", &hakan());
        assert_eq!(result.is_ok(), ok, "{lines:?}: {result:?}");
    }
}

/// ATM-1111: a comment lands on whatever the page shows. On rounds that end at no commit, a view of round N since the
/// base holds the files earlier rounds changed, so a comment on one is placed on round N; a file only a later round
/// changes isn't in round N's
#[test]
fn a_comment_is_on_any_file_a_view_of_its_round_shows() {
    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    let mut first = round(&agent());
    first.kind = RoundKind::Files;
    reviews
        .create(&NewReview {
            first,
            ..new_review(Status::Waiting)
        })
        .unwrap();
    let mut second = round(&agent());
    second.kind = RoundKind::Files;
    reviews
        .add_round(&cr(1), &with_files(second, vec![changed("b.rs")]))
        .unwrap();
    let mut third = round(&agent());
    third.kind = RoundKind::Files;
    reviews
        .add_round(&cr(1), &with_files(third, vec![changed("c.rs")]))
        .unwrap();
    // Round 2 since the base: a.rs, from round 1, and b.rs, its own
    for path in ["a.rs", "b.rs"] {
        reviews
            .comment(&cr(1), &on(path, 2), "Shown.", &hakan())
            .unwrap_or_else(|e| panic!("{path}: {e}"));
    }
    // c.rs only from round 3
    match reviews.comment(&cr(1), &on("c.rs", 2), "Not yet.", &hakan()) {
        Err(Error::Invalid(message)) => assert!(
            message.contains("c.rs isn't one of the files round 2 shows"),
            "{message}"
        ),
        other => panic!("{other:?}"),
    }
    let review = served(reviews.store(), &cr(1)).unwrap();
    assert_eq!(review.chains.len(), 2);
    assert!(review.chains.iter().all(|c| c.anchor.round == Some(2)));
}

/// CR-520: a round that stored its change after one at a commit shows that commit's whole tree under its change, so a
/// comment on it is taken on any file, as on the commit's round: whether it is there is version control's to say
#[test]
fn a_stored_round_after_a_commit_round_takes_a_comment_on_any_file() {
    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    reviews.create(&new_review(Status::Waiting)).unwrap();
    let mut second = round(&agent());
    second.kind = RoundKind::Files;
    reviews
        .add_round(&cr(1), &with_files(second, vec![changed("b.rs")]))
        .unwrap();
    reviews
        .comment(&cr(1), &on("src/untouched.rs", 2), "Taken.", &hakan())
        .unwrap();
}

/// ATM-1130: on rounds that end at a commit, a comment is taken on any file the page shows: one a later round changes,
/// or one no round changed, as the page shows a whole tree. Whether the commit has it is version control's to say.
#[test]
fn on_a_round_ending_at_a_commit_a_comment_is_taken_on_any_file() {
    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    reviews.create(&new_review(Status::Waiting)).unwrap();
    let mut second = round(&agent());
    second.files = vec![changed("c.rs")];
    reviews.add_round(&cr(1), &second).unwrap();
    for path in ["a.rs", "c.rs", "src/untouched.rs"] {
        reviews
            .comment(&cr(1), &on(path, 1), "Taken.", &hakan())
            .unwrap_or_else(|e| panic!("{path}: {e}"));
    }
    // Still no control character in its path
    let refused = reviews
        .comment(&cr(1), &on("a\nb.rs", 1), "Hm.", &hakan())
        .unwrap_err();
    assert!(
        refused.to_string().contains("control character"),
        "{refused}"
    );
    assert_eq!(served(reviews.store(), &cr(1)).unwrap().chains.len(), 3);
}

#[test]
fn anyone_comments_on_a_round_the_review_has_and_replies_with_some_text() {
    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    reviews.create(&new_review(Status::Draft)).unwrap();
    reviews.add_round(&cr(1), &round(&agent())).unwrap();
    // On either round, by anyone, a draft too
    let first = reviews
        .comment(&cr(1), &on("a.rs", 1), "On round 1.", &someone())
        .unwrap()
        .comment;
    reviews
        .comment(&cr(1), &on("a.rs", 2), "On round 2.", &agent())
        .unwrap();
    for (body, round) in [("No round 0.", 0), ("No round 3.", 3)] {
        assert!(matches!(
            reviews.comment(&cr(1), &on("a.rs", round), body, &hakan()),
            Err(Error::Invalid(_))
        ));
    }
    assert!(matches!(
        reviews.comment(&cr(1), &on("a.rs", 1), "\n\t ", &hakan()),
        Err(Error::Invalid(_))
    ));
    // A reply needs text too, and a comment that is there
    assert!(matches!(
        reviews.reply(&cr(1), &first, "  ", &hakan()),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        reviews.reply(&cr(1), &CommentId("c9".into()), "Hm.", &hakan()),
        Err(Error::NotFound(_))
    ));
    let reply = reviews
        .reply(&cr(1), &first, "Hm.", &someone())
        .unwrap()
        .comment;
    let review = served(reviews.store(), &cr(1)).unwrap();
    assert_eq!(review.chains.len(), 2);
    assert_eq!(review.comment(&reply).unwrap().author, someone());
}

#[test]
fn a_reply_is_edited_by_its_author_only_and_a_missing_comment_is_not_found() {
    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    reviews.create(&new_review(Status::Waiting)).unwrap();
    let question = reviews
        .comment(&cr(1), &on("a.rs", 1), "Why?", &hakan())
        .unwrap()
        .comment;
    let answer = reviews
        .reply(&cr(1), &question, "Because.", &agent())
        .unwrap()
        .comment;
    // Not even a reviewer edits another's words
    assert!(is_refused(&reviews.edit(&cr(1), &answer, "No.", &hakan())));
    reviews
        .edit(&cr(1), &answer, "Because, edited.", &agent())
        .unwrap();
    assert_eq!(
        served(reviews.store(), &cr(1))
            .unwrap()
            .comment(&answer)
            .unwrap()
            .body,
        "Because, edited."
    );
    assert!(matches!(
        reviews.edit(&cr(1), &CommentId("c9".into()), "x", &agent()),
        Err(Error::NotFound(_))
    ));
}

/// ATM-723: the one rule the page's Edit and `edit` share. Its author's comment or reply, in any status, an ended
/// review's too (ATM-1111); never another's, never a poke
#[test]
fn may_edit_is_its_authors_in_any_status_never_a_poke() {
    for status in TABLE_STATUSES {
        let mut store = MemoryStore::new();
        let reference = at(&mut store, status);
        let mut reviews = Reviews::new(&mut store);
        let question = reviews
            .comment(&reference, &on("a.rs", 1), "Why?", &hakan())
            .unwrap()
            .comment;
        let answer = reviews
            .reply(&reference, &question, "Because.", &agent())
            .unwrap()
            .comment;
        let poke = reviews
            .poke(&reference, "Where are we?", &hakan())
            .unwrap()
            .comment;
        let review = store.review(&reference).unwrap();
        let may = |id: &CommentId, by: &Actor| {
            let (_, c) = review.published_comment(id).unwrap();
            rules::may_edit(&c.content.id, &c.content.author, c.content.kind, by).is_ok()
        };
        let seen = [
            may(&question, &hakan()),
            may(&answer, &agent()),
            may(&question, &agent()),
            may(&answer, &hakan()),
            may(&poke, &hakan()),
        ];
        assert_eq!(seen, [true, true, false, false, false], "{status:?}");
    }
}

#[test]
fn a_comment_is_resolved_and_reopened_by_a_decider_or_its_author_only() {
    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    reviews.create(&new_review(Status::Waiting)).unwrap();
    let question = reviews
        .comment(&cr(1), &on("a.rs", 1), "Why?", &hakan())
        .unwrap()
        .comment;
    assert!(is_refused(&reviews.resolve(
        &cr(1),
        &question,
        true,
        &someone()
    )));
    reviews.resolve(&cr(1), &question, true, &hakan()).unwrap();
    reviews.resolve(&cr(1), &question, false, &hakan()).unwrap();
    let resolved = |reviews: &Reviews<'_, MemoryStore>| {
        served(reviews.store(), &cr(1))
            .unwrap()
            .comment(&question)
            .unwrap()
            .resolved
    };
    assert_eq!(resolved(&reviews), Some(false));
    assert!(matches!(
        reviews.resolve(&cr(1), &CommentId("c9".into()), true, &hakan()),
        Err(Error::NotFound(_))
    ));
    // With no reviewers named, anyone but the review's author decides, so resolves another's comment
    let mut open = new_review(Status::Waiting);
    open.reviewers.clear();
    reviews.create(&open).unwrap();
    let note = reviews
        .comment(&cr(2), &on("a.rs", 1), "Note.", &hakan())
        .unwrap()
        .comment;
    assert!(is_refused(&reviews.resolve(&cr(2), &note, true, &agent())));
    reviews.resolve(&cr(2), &note, true, &someone()).unwrap();
}

/// A comment and a reply in every status, a review sent back too (ATM-597) and an ended one (ATM-1111): talking about
/// the changes goes on whatever was decided
#[test]
fn a_review_takes_comments_and_replies_whatever_its_status() {
    for status in TABLE_STATUSES {
        let mut store = MemoryStore::new();
        let reference = at(&mut store, status);
        let mut reviews = Reviews::new(&mut store);
        let anchor = Anchor {
            round: Some(1),
            ..Anchor::default()
        };
        let id = reviews
            .comment(&reference, &anchor, "Why this?", &hakan())
            .unwrap_or_else(|e| panic!("{status:?}: {e}"))
            .comment;
        reviews
            .reply(&reference, &id, "Because.", &agent())
            .unwrap_or_else(|e| panic!("{status:?}: {e}"));
        let review = served(&store, &reference).unwrap();
        assert_eq!(review.header.status, status);
        assert_eq!(review.chains[0].comments[0].replies.len(), 1, "{status:?}");
    }
}
