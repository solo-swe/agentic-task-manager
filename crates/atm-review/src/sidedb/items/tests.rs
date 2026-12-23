//! A review as items and back: a code review and a live review with every part the same through their items' fields,
//! whatever order the parts come in; what a review on sidedb can't keep refused; an item that doesn't read none; the
//! parts of another review, and a chain without its first comment, left out.

use atm_common::review::{ChainId, CommentId};
use atm_vcs::fake::id;
use atm_vcs::{LineNumber, LineOrigin};

use super::*;
use crate::code_review::{Chain, ChainPlace, Comment, CommentContent, Resolution};

fn at(minute: u32) -> Instant {
    Instant::parse(&format!("2026-12-01T10:{minute:02}:00Z")).unwrap()
}

fn ann() -> Actor {
    Actor::named("Ann")
}

fn agent() -> Actor {
    Actor::named("claude:1")
}

fn path(p: &str) -> ProjectPath {
    ProjectPath::parse(p).unwrap()
}

fn data(status: Status) -> ReviewData {
    ReviewData {
        title: ReviewTitle::new("The change"),
        summary: Markdown::new("What to check\n\n- this"),
        status,
        author: Some(agent()),
        worker: Some(Takeover {
            by: Actor::named("claude:2"),
            from: Some(agent()),
            at: at(30),
        }),
        reviewers: vec![ann()],
        created: at(0),
        updated: at(40),
    }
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

/// `comment`, its author's draft
fn drafted(mut comment: Comment) -> Comment {
    comment.content.state = CommentState::Draft;
    comment
}

fn chain(id: &str, anchor: Anchor, made_in: u32, first: Comment) -> Chain {
    Chain {
        id: ChainId(id.into()),
        place: ChainPlace {
            anchor,
            made_in: RoundNumber::new(made_in).unwrap(),
            snippet: None,
        },
        first,
        replies: Vec::new(),
        resolution: None,
    }
}

fn origin(commit: &str, file: &str, line: u32) -> Anchor {
    Anchor::Line(LineOrigin {
        commit: id(commit),
        path: path(file),
        line: LineNumber(line),
    })
}

fn commit_round(number: u32, commit: &str) -> Round {
    Round {
        content: RoundContent {
            number: RoundNumber::new(number).unwrap(),
            version: Box::new(CommitCodeVersion {
                commit: CommitId::new(id(commit)),
            }),
            note: Markdown::new(format!("round {number}\n\nmore")),
            by: agent(),
        },
        at: at(number),
    }
}

fn identity() -> ReviewIdentity {
    ReviewIdentity::numbered(ReviewId("0193a1b2-0000-7000-8000-00000000abcd".into()), 7)
}

/// The chains of each anchor: a resolved one with a snippet, replies (one a draft, two at one minute), a live line
/// begun by a draft, a whole file, and a poke on the review
fn every_chain() -> Vec<Chain> {
    let mut resolved = chain(
        "t1",
        origin("a", "src/app.rs", 40),
        1,
        comment("c1", &ann(), 10, "Why zero?"),
    );
    resolved.place.snippet = Some(Snippet::new("let total = 0;\n\n// next"));
    resolved.replies = vec![
        comment("c9", &agent(), 11, "Fixed."),
        comment("c10", &ann(), 11, "Same minute, later number"),
        drafted(comment("c11", &ann(), 12, "Thanks, but")),
    ];
    resolved.resolution = Some(Resolution {
        by: ann(),
        at: at(13),
    });
    let live = chain(
        "t2",
        Anchor::Live(LivePosition {
            path: path("w.rs"),
            line: LineNumber(4),
            content: "if a --> b { <x> }".into(),
        }),
        2,
        drafted(comment("c4", &ann(), 14, "A draft")),
    );
    let file = chain(
        "t3",
        Anchor::File(FileVersion {
            commit: CommitId::new(id("b")),
            path: path("docs/plan.md"),
        }),
        2,
        comment("c5", &ann(), 15, "The whole file"),
    );
    let mut poke = chain("t4", Anchor::Review, 2, comment("c6", &ann(), 16, ""));
    poke.first.content.kind = CommentKind::Poke;
    vec![resolved, live, file, poke]
}

/// A code review with every part a review on sidedb keeps
fn every_part() -> CodeReview {
    let mut code = CodeReview::starting_at(
        identity(),
        data(Status::ChangesRequested),
        vec![
            TaskHandle::parse("ATM-1").unwrap(),
            TaskHandle::parse("T-002").unwrap(),
        ],
        Box::new(CommitCodeVersion {
            commit: CommitId::new(id("base")),
        }),
    );
    code.references = vec![TaskHandle::parse("ATM-9").unwrap()];
    code.submodule = Some(path("lib/core"));
    code.restore_round(commit_round(1, "a")).unwrap();
    code.restore_round(commit_round(2, "b")).unwrap();
    for c in every_chain() {
        code.add_chain(c).unwrap();
    }
    code
}

fn live_review() -> LiveReview {
    LiveReview {
        identity: identity(),
        data: data(Status::Closed),
        baseline: CommitId::new(id("base")),
        chains: every_chain(),
    }
}

/// `review`'s items, each through its fields, as a store reads them back
fn stored(review: &ReviewModel) -> Vec<ReviewItem> {
    items_of(review)
        .unwrap()
        .iter()
        .map(|item| ReviewItem::decode(item.kind(), &item.fields().unwrap()).expect("it reads"))
        .collect()
}

/// The review `items` make, the review's item first, its parts in the order given
fn read_back(items: Vec<ReviewItem>) -> Result<ReviewModel> {
    let mut items = items.into_iter();
    let Some(ReviewItem::Review(review)) = items.next() else {
        panic!("the review's item first");
    };
    review_of(&review, items.collect())
}

#[test]
fn a_code_review_reads_back_from_its_items_as_it_was() {
    let review = ReviewModel::Code(every_part());
    let items = stored(&review);
    let kinds: Vec<&str> = items.iter().map(ReviewItem::kind).collect();
    assert_eq!(
        kinds,
        [
            "review", "round", "round", "chain", "comment", "comment", "comment", "comment",
            "chain", "comment", "chain", "comment", "chain", "comment"
        ]
    );
    assert!(
        items
            .iter()
            .all(|item| item.review() == Some(&identity().id))
    );
    assert_eq!(read_back(items.clone()).unwrap(), review);
    // Whatever order the parts come in
    let mut reversed = items;
    reversed[1..].reverse();
    assert_eq!(read_back(reversed).unwrap(), review);
}

#[test]
fn a_live_review_reads_back_from_its_items_as_it_was() {
    let review = ReviewModel::Live(live_review());
    let items = stored(&review);
    assert!(
        !items.iter().any(|item| item.kind() == ROUND),
        "a live review has no rounds"
    );
    assert_eq!(read_back(items).unwrap(), review);
}

#[test]
fn a_code_review_of_files_reviewed_whole_starts_from_no_files() {
    let mut code = every_part();
    code = CodeReview::starting_at(
        code.identity().clone(),
        code.data.clone(),
        code.covers.clone(),
        Box::new(no_files()),
    );
    let review = ReviewModel::Code(code);
    let items = stored(&review);
    let ReviewItem::Review(fields) = &items[0] else {
        panic!("the review's item");
    };
    assert_eq!(fields.baseline, None);
    assert_eq!(read_back(items).unwrap(), review);
}

/// Each kind's fields as its item holds them: the review's kind and status by name, a round's commit, a chain's anchor
/// tagged by what it is on, a draft's state
#[test]
fn each_items_fields_are_as_sidedb_keeps_them() {
    let items = items_of(&ReviewModel::Code(every_part())).unwrap();
    let text = |s: &str| Scalar::String(s.into());
    let review = items[0].fields().unwrap();
    assert_eq!(review["kind"], text("code"));
    assert_eq!(review["status"], text("changes_requested"));
    assert_eq!(review["number"], Scalar::Int(7));
    assert_eq!(
        review["covers"],
        Scalar::List(vec![text("ATM-1"), text("T-002")])
    );
    let round = items[1].fields().unwrap();
    assert_eq!(round["commit"], text(id("a").as_str()));
    assert_eq!(round["number"], Scalar::Int(1));
    let chain = items[3].fields().unwrap();
    let Scalar::Map(anchor) = &chain["anchor"] else {
        panic!("an anchor is an object");
    };
    assert_eq!(anchor["on"], text("line"));
    assert_eq!(anchor["line"], Scalar::Int(40));
    assert_eq!(chain["first"], text("c1"));
    let draft = items[7].fields().unwrap();
    assert_eq!(
        (&draft["id"], &draft["state"]),
        (&text("c11"), &text("draft"))
    );
    let rewrite = RewriteFields::of(&Rewrite {
        source: crate::code_review::RewriteSource::Hook {
            edit: crate::code_review::HistoryEdit::Amend,
        },
        pairs: vec![crate::code_review::CommitPair {
            old: CommitId::new(id("a")),
            new: Some(CommitId::new(id("b"))),
            line_moves: crate::code_review::LineMoves::default(),
        }],
    });
    let item = ReviewItem::Rewrite(rewrite.clone());
    assert_eq!(
        (item.kind(), item.review()),
        (REWRITE, None),
        "a rewrite is the project's"
    );
    assert_eq!(
        ReviewItem::decode(REWRITE, &item.fields().unwrap()),
        Some(item)
    );
    assert_eq!(rewrite.id, rewrite.rewrite.id());
}

#[test]
fn a_value_that_isnt_an_object_or_cant_be_kept_is_no_items_fields() {
    let not_an_object = fields_of(ROUND, &3).unwrap_err().to_string();
    assert!(not_an_object.contains("isn't an object"), "{not_an_object}");
    let bad_key = fields_of(ROUND, &BTreeMap::from([((1, 2), 3)]))
        .unwrap_err()
        .to_string();
    assert!(bad_key.contains("a map's key"), "{bad_key}");
}

#[test]
fn a_round_or_a_baseline_that_stored_its_change_is_refused() {
    let stored_change = || -> Box<dyn CodeVersion> {
        Box::new(DiffCodeVersion {
            base: Some(CommitId::new(id("b"))),
            patch: Patch("diff --git a/w.rs b/w.rs\n".into()),
        })
    };
    let mut code = every_part();
    let mut third = commit_round(3, "c");
    third.content.version = stored_change();
    code.restore_round(third).unwrap();
    let refused = items_of(&ReviewModel::Code(code)).unwrap_err();
    assert!(
        matches!(&refused, Error::Refused(m) if m.contains("round 3")),
        "{refused}"
    );
    let from_change = CodeReview::starting_at(
        identity(),
        data(Status::Waiting),
        Vec::new(),
        stored_change(),
    );
    assert!(matches!(
        items_of(&ReviewModel::Code(from_change)),
        Err(Error::Refused(_))
    ));
}

#[test]
fn an_item_that_doesnt_read_as_its_kind_is_none() {
    let items = items_of(&ReviewModel::Code(every_part())).unwrap();
    let mut round = items[1].fields().unwrap();
    // A commit named by anything but its full ID never reaches the VCS
    for commit in ["HEAD", "--output=x", "abc123", ""] {
        round.insert("commit".into(), Scalar::String(commit.into()));
        assert_eq!(ReviewItem::decode(ROUND, &round), None, "{commit}");
    }
    let review = items[0].fields().unwrap();
    assert_eq!(
        ReviewItem::decode("task", &review),
        None,
        "a kind it hasn't"
    );
    let mut no_id = review;
    no_id.remove("id");
    assert_eq!(ReviewItem::decode(REVIEW, &no_id), None);
}

#[test]
fn another_reviews_parts_and_a_chain_without_its_first_comment_are_left_out() {
    let review = ReviewModel::Code(every_part());
    let mut items = stored(&review);
    let mut other = ReviewModel::Code(every_part());
    if let ReviewModel::Code(code) = &mut other {
        *code = CodeReview::starting_at(
            ReviewIdentity::numbered(ReviewId("other".into()), 8),
            code.data.clone(),
            Vec::new(),
            Box::new(no_files()),
        );
        code.restore_round(commit_round(1, "x")).unwrap();
        code.add_chain(chain(
            "t9",
            Anchor::Review,
            1,
            comment("c90", &ann(), 20, "Elsewhere"),
        ))
        .unwrap();
    }
    items.extend(stored(&other).into_iter().skip(1));
    assert_eq!(read_back(items.clone()).unwrap(), review);
    // The poke's first comment not synced yet: the chain isn't shown until it is
    items.retain(|item| !matches!(item, ReviewItem::Comment(c) if c.id.0 == "c6"));
    let ReviewModel::Code(read) = read_back(items).unwrap() else {
        panic!("a code review");
    };
    let chains: Vec<&str> = read.chains().iter().map(|c| c.id.0.as_str()).collect();
    assert_eq!(chains, ["t1", "t2", "t3"]);
}

#[test]
fn a_review_that_cant_be_known_from_its_items_is_invalid() {
    let review = ReviewModel::Code(every_part());
    // A chain made in a round the review hasn't (its rounds not synced yet)
    let without_rounds: Vec<ReviewItem> = stored(&review)
        .into_iter()
        .filter(|item| item.kind() != ROUND)
        .collect();
    assert!(matches!(read_back(without_rounds), Err(Error::Invalid(_))));
    // Rounds that aren't 1, 2, … in order
    let without_first: Vec<ReviewItem> = stored(&review)
        .into_iter()
        .filter(|item| !matches!(item, ReviewItem::Round(r) if r.number.get() == 1))
        .collect();
    assert!(matches!(read_back(without_first), Err(Error::Invalid(_))));
    // A task key that isn't one
    let mut items = stored(&review);
    if let ReviewItem::Review(fields) = &mut items[0] {
        fields.covers.push("not a key".into());
    }
    assert!(matches!(read_back(items), Err(Error::Invalid(m)) if m.contains("not a key")));
    // A live review without its baseline
    let mut live = stored(&ReviewModel::Live(live_review()));
    if let ReviewItem::Review(fields) = &mut live[0] {
        fields.baseline = None;
    }
    assert!(matches!(read_back(live), Err(Error::Invalid(m)) if m.contains("baseline")));
}
