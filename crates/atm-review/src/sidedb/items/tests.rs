//! A review as items and back: a code review and a live review with every part the same through their items' fields,
//! whatever order the parts come in; a baseline a review on sidedb can't keep refused; an item that doesn't read none;
//! another review's parts, and a reply whose chain is gone, left out; numbers and IDs taken apart settled; and a write
//! planned as only what changed.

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

fn item_id(n: usize) -> ItemId {
    format!("01900000-0000-7000-8000-{n:012}").parse().unwrap()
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

/// Round `number`, a change stored on `b`
fn change_round(number: u32) -> Round {
    let mut round = commit_round(number, "b");
    round.content.version = Box::new(DiffCodeVersion {
        base: Some(CommitId::new(id("b"))),
        patch: Patch("diff --git a/w.rs b/w.rs\n".into()),
    });
    round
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

/// A code review with every part a review on sidedb keeps: commit rounds and one that stored its change, and every
/// kind of chain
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
    code.restore_round(change_round(3)).unwrap();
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

/// The items of `review`'s chains: chain i is item 100 + i
fn chain_items(review: &ReviewModel) -> BTreeMap<ChainId, ItemId> {
    review
        .chains()
        .iter()
        .zip(100..)
        .map(|(c, n)| (c.id.clone(), item_id(n)))
        .collect()
}

/// `review` as a store holds it: each item through its fields, the review's item 1, a chain's its own, any other the
/// next from 10
fn held(review: &ReviewModel) -> HeldReview {
    let chains = chain_items(review);
    let mut head = None;
    let mut parts = Vec::new();
    for (n, item) in (10..).zip(items_of(review, &chains).unwrap()) {
        let item = ReviewItem::decode(item.kind(), &item.fields().unwrap()).expect("it reads");
        match item {
            ReviewItem::Review(fields) => head = Some(fields),
            ReviewItem::Chain(chain) => parts.push((chains[&chain.id], ReviewItem::Chain(chain))),
            part => parts.push((item_id(n), part)),
        }
    }
    HeldReview {
        item: item_id(1),
        review: head.expect("the review's item"),
        parts,
    }
}

fn read_back(held: &HeldReview) -> Result<ReviewModel> {
    held.settled().map(|settled| settled.review)
}

#[test]
fn a_code_review_reads_back_from_its_items_as_it_was() {
    let review = ReviewModel::Code(every_part());
    let items = items_of(&review, &chain_items(&review)).unwrap();
    let kinds: Vec<&str> = items.iter().map(ReviewItem::kind).collect();
    assert_eq!(
        kinds,
        [
            "review", "round", "round", "round", "chain", "comment", "comment", "comment", "chain",
            "chain", "chain"
        ],
        "a chain's first comment is its chain's"
    );
    assert!(
        items
            .iter()
            .all(|item| item.review() == Some(&identity().id))
    );
    let mut held = held(&review);
    assert_eq!(read_back(&held).unwrap(), review);
    // Whatever order the parts come in
    held.parts.reverse();
    assert_eq!(read_back(&held).unwrap(), review);
}

#[test]
fn a_live_review_reads_back_from_its_items_as_it_was() {
    let review = ReviewModel::Live(live_review());
    let held = held(&review);
    assert!(
        !held.parts.iter().any(|(_, item)| item.kind() == ROUND),
        "a live review has no rounds"
    );
    assert_eq!(read_back(&held).unwrap(), review);
}

#[test]
fn a_code_review_of_files_reviewed_whole_starts_from_no_files() {
    let code = every_part();
    let code = CodeReview::starting_at(
        code.identity().clone(),
        code.data.clone(),
        code.covers.clone(),
        Box::new(no_files()),
    );
    let review = ReviewModel::Code(code);
    let held = held(&review);
    assert_eq!(held.review.baseline, None);
    assert_eq!(read_back(&held).unwrap(), review);
}

/// Each kind's fields as its item holds them: the review's kind and status by name, a round's version tagged by what
/// it is, a chain's anchor by what it is on with its first comment, a reply's chain by its item, a draft's state
#[test]
fn each_items_fields_are_as_sidedb_keeps_them() {
    let review = ReviewModel::Code(every_part());
    let items = items_of(&review, &chain_items(&review)).unwrap();
    let text = |s: &str| Scalar::String(s.into());
    let map = |pairs: &[(&str, Scalar)]| {
        Scalar::Map(
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let fields = items[0].fields().unwrap();
    assert_eq!(fields["kind"], text("code"));
    assert_eq!(fields["status"], text("changes_requested"));
    assert_eq!(fields["number"], Scalar::Int(7));
    assert_eq!(
        fields["covers"],
        Scalar::List(vec![text("ATM-1"), text("T-002")])
    );
    let round = items[1].fields().unwrap();
    assert_eq!(
        round["version"],
        map(&[("of", text("commit")), ("commit", text(id("a").as_str()))])
    );
    assert_eq!(round["number"], Scalar::Int(1));
    assert_eq!(
        items[3].fields().unwrap()["version"],
        map(&[
            ("of", text("change")),
            ("base", text(id("b").as_str())),
            ("patch", text("diff --git a/w.rs b/w.rs\n"))
        ])
    );
    let chain = items[4].fields().unwrap();
    let Scalar::Map(anchor) = &chain["anchor"] else {
        panic!("an anchor is an object");
    };
    assert_eq!(anchor["on"], text("line"));
    assert_eq!(anchor["line"], Scalar::Int(40));
    assert_eq!(
        (&chain["comment"], &chain["body"]),
        (&text("c1"), &text("Why zero?"))
    );
    let draft = items[7].fields().unwrap();
    assert_eq!(
        (&draft["id"], &draft["state"], &draft["chain"]),
        (
            &text("c11"),
            &text("draft"),
            &text(&item_id(100).to_string())
        )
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
        (item.kind(), item.review(), item.key()),
        (REWRITE, None, None),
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

/// A baseline that stored its change (an older atm's review) can't be kept; a reply can't be kept before its chain
/// has an item to name
#[test]
fn what_a_review_on_sidedb_cant_keep_is_refused() {
    let from_change = CodeReview::starting_at(
        identity(),
        data(Status::Waiting),
        Vec::new(),
        change_round(1).content.version,
    );
    assert!(matches!(
        items_of(&ReviewModel::Code(from_change), &BTreeMap::new()),
        Err(Error::Refused(_))
    ));
    let review = ReviewModel::Code(every_part());
    let no_item = items_of(&review, &BTreeMap::new()).unwrap_err().to_string();
    assert!(no_item.contains("chain t1 has no item yet"), "{no_item}");
}

#[test]
fn an_item_that_doesnt_read_as_its_kind_is_none() {
    let review = ReviewModel::Code(every_part());
    let items = items_of(&review, &chain_items(&review)).unwrap();
    let mut round = items[1].fields().unwrap();
    // A commit named by anything but its full ID never reaches the VCS
    for commit in ["HEAD", "--output=x", "abc123", ""] {
        round.insert(
            "version".into(),
            Scalar::Map(BTreeMap::from([
                ("of".into(), Scalar::String("commit".into())),
                ("commit".into(), Scalar::String(commit.into())),
            ])),
        );
        assert_eq!(ReviewItem::decode(ROUND, &round), None, "{commit}");
    }
    // Nor does a chain's anchor naming its commit so
    let mut chain = items[4].fields().unwrap();
    let Some(Scalar::Map(anchor)) = chain.get_mut("anchor") else {
        panic!("an anchor is an object");
    };
    anchor.insert("commit".into(), Scalar::String("HEAD".into()));
    assert_eq!(ReviewItem::decode(CHAIN, &chain), None);
    let fields = items[0].fields().unwrap();
    assert_eq!(
        ReviewItem::decode("task", &fields),
        None,
        "a kind it hasn't"
    );
    let mut no_id = fields;
    no_id.remove("id");
    assert_eq!(ReviewItem::decode(REVIEW, &no_id), None);
    // A reply naming its chain by anything but an item's ID
    let mut reply = items[5].fields().unwrap();
    reply.insert("chain".into(), Scalar::String("t1".into()));
    assert_eq!(ReviewItem::decode(COMMENT, &reply), None);
}

#[test]
fn another_reviews_parts_and_a_reply_whose_chain_is_gone_are_left_out() {
    let review = ReviewModel::Code(every_part());
    let mut mine = held(&review);
    let mut other = CodeReview::starting_at(
        ReviewIdentity::numbered(ReviewId("other".into()), 8),
        data(Status::Waiting),
        Vec::new(),
        Box::new(no_files()),
    );
    other.restore_round(commit_round(1, "x")).unwrap();
    let mut elsewhere = chain(
        "t9",
        Anchor::Review,
        1,
        comment("c90", &ann(), 20, "Elsewhere"),
    );
    elsewhere.replies = vec![comment("c91", &ann(), 21, "Here too")];
    other.add_chain(elsewhere).unwrap();
    // Another review's parts, under items of their own: its chain's (100) is renamed with its reply's link to it
    let others = held(&ReviewModel::Code(other));
    for (n, (_, item)) in (500..).zip(others.parts) {
        let item = match item {
            ReviewItem::Comment(mut reply) => {
                reply.chain = ChainItem(item_id(600));
                ReviewItem::Comment(reply)
            }
            ReviewItem::Chain(chain) => {
                mine.parts.push((item_id(600), ReviewItem::Chain(chain)));
                continue;
            }
            part => part,
        };
        mine.parts.push((item_id(n), item));
    }
    assert_eq!(read_back(&mine).unwrap(), review);
    // The resolved chain removed on another replica: its replies aren't shown
    mine.parts.retain(|(id, _)| *id != item_id(100));
    let ReviewModel::Code(read) = read_back(&mine).unwrap() else {
        panic!("a code review");
    };
    let chains: Vec<&str> = read.chains().iter().map(|c| c.id.0.as_str()).collect();
    assert_eq!(chains, ["t2", "t3", "t4"]);
    assert!(read.chains().iter().all(|c| c.replies.is_empty()));
}

#[test]
fn a_review_that_cant_be_known_from_its_items_is_invalid() {
    let review = ReviewModel::Code(every_part());
    // A chain made in a round the review hasn't (its rounds not synced yet)
    let mut without_rounds = held(&review);
    without_rounds
        .parts
        .retain(|(_, item)| item.kind() != ROUND);
    assert!(matches!(read_back(&without_rounds), Err(Error::Invalid(_))));
    // A task key that isn't one
    let mut bad_key = held(&review);
    bad_key.review.covers.push("not a key".into());
    assert!(matches!(read_back(&bad_key), Err(Error::Invalid(m)) if m.contains("not a key")));
    let mut bad_reference = held(&review);
    bad_reference.review.references.push("?".into());
    assert!(matches!(read_back(&bad_reference), Err(Error::Invalid(_))));
    // A live review without its baseline
    let mut live = held(&ReviewModel::Live(live_review()));
    live.review.baseline = None;
    assert!(matches!(read_back(&live), Err(Error::Invalid(m)) if m.contains("baseline")));
}

/// Two replicas apart each took round 4, chain t5 with comment c12, and reply c13 in it: read, the rounds are numbered
/// in the order they were added, and the later chain and comments take the next free IDs, each reply in its own chain
#[test]
fn numbers_and_ids_taken_apart_are_settled() {
    let mine = every_part();
    let mut held = held(&ReviewModel::Code(mine));
    let review = identity().id;
    for (replica, minute) in [(0, 50), (1, 51)] {
        let chain_item = item_id(300 + replica);
        held.parts.push((
            item_id(310 + replica),
            ReviewItem::Round(RoundFields {
                review: review.clone(),
                number: RoundNumber::new(4).unwrap(),
                version: RoundVersion::Commit {
                    commit: CommitId::new(id("c")),
                },
                note: Markdown::new(format!("replica {replica}")),
                by: agent(),
                at: at(minute),
            }),
        ));
        held.parts.push((
            chain_item,
            ReviewItem::Chain(chain_fields(
                &review,
                &chain(
                    "t5",
                    Anchor::Review,
                    4,
                    comment("c12", &ann(), minute, "Apart"),
                ),
            )),
        ));
        held.parts.push((
            item_id(320 + replica),
            ReviewItem::Comment(reply_fields(
                &review,
                ChainItem(chain_item),
                &comment("c13", &agent(), minute + 1, &format!("reply {replica}")),
            )),
        ));
    }
    let settled = held.settled().unwrap();
    let read = &settled.review;
    let notes: Vec<(u32, &str)> = read
        .rounds()
        .iter()
        .map(|r| (r.content.number.get(), r.content.note.as_str()))
        .collect();
    assert_eq!(&notes[3..], [(4, "replica 0"), (5, "replica 1")]);
    let late: Vec<(&str, &str, &str, &str)> = read.chains()[4..]
        .iter()
        .map(|c| {
            (
                c.id.0.as_str(),
                c.first.content.id.0.as_str(),
                c.replies[0].content.id.0.as_str(),
                c.replies[0].content.body.as_str(),
            )
        })
        .collect();
    assert_eq!(
        late,
        [
            ("t5", "c12", "c13", "reply 0"),
            ("t6", "c14", "c15", "reply 1")
        ]
    );
    assert_eq!(
        settled.items[&PartKey::Round(RoundNumber::new(5).unwrap())],
        item_id(311)
    );
    assert_eq!(
        settled.items[&PartKey::Chain(ChainId("t6".into()))],
        item_id(301)
    );
    assert_eq!(
        settled.items[&PartKey::Comment(CommentId("c15".into()))],
        item_id(321)
    );
    // Written as read: the later items' numbers and IDs, and nothing else
    let lines = held.plan(&settled, read).unwrap();
    let targets: Vec<&LineTarget> = lines.iter().map(|l| &l.target).collect();
    assert_eq!(
        targets,
        [
            &LineTarget::Update(item_id(311)),
            &LineTarget::Update(item_id(301)),
            &LineTarget::Update(item_id(321)),
        ]
    );
    assert_eq!(
        lines[1].ops,
        [
            ItemOp::Set {
                field: "comment".into(),
                value: Scalar::String("c14".into())
            },
            ItemOp::Set {
                field: "id".into(),
                value: Scalar::String("t6".into())
            },
        ]
    );
}

/// A write is only what changed: nothing for the review as it was; a summary and a body edited as text; a part added
/// created, a part removed deleted
#[test]
fn a_write_is_planned_as_only_what_changed() {
    let before = ReviewModel::Code(every_part());
    let held = held(&before);
    let settled = held.settled().unwrap();
    assert_eq!(held.plan(&settled, &before).unwrap(), [], "nothing changed");
    let mut after = settled.review.clone();
    let ReviewModel::Code(code) = &mut after else {
        panic!("a code review");
    };
    code.data.summary = Markdown::new("What to check now");
    code.chains_mut()[1].first.content.body = Markdown::new("Published");
    code.chains_mut()[0].replies.remove(0);
    code.add_chain(chain(
        "t5",
        Anchor::Review,
        3,
        comment("c12", &ann(), 50, "New"),
    ))
    .unwrap();
    let lines = held.plan(&settled, &after).unwrap();
    let summary = lines
        .iter()
        .find(|l| l.target == LineTarget::Update(item_id(1)))
        .unwrap();
    assert_eq!(
        summary.ops,
        [ItemOp::SetText {
            field: "summary".into(),
            text: "What to check now".into()
        }]
    );
    let body = lines
        .iter()
        .find(|l| l.target == LineTarget::Update(item_id(101)))
        .unwrap();
    assert_eq!(
        body.ops,
        [ItemOp::SetText {
            field: "body".into(),
            text: "Published".into()
        }]
    );
    assert!(lines.iter().any(|l| l.target == LineTarget::Create(CHAIN)));
    let deleted: Vec<&ImportLine> = lines.iter().filter(|l| l.ops == [ItemOp::Delete]).collect();
    assert_eq!(deleted.len(), 1, "the reply removed");
    assert_eq!(lines.len(), 4);
}

/// A new review is all created, in its parts' order
#[test]
fn a_new_review_is_written_as_its_items_created() {
    let live = ReviewModel::Live(LiveReview {
        chains: Vec::new(),
        ..live_review()
    });
    let lines = new_review_lines(&live).unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].target, LineTarget::Create(REVIEW));
    assert!(lines[0].ops.contains(&ItemOp::SetText {
        field: "summary".into(),
        text: "What to check\n\n- this".into()
    }));
}
