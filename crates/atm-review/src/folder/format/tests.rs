//! ADR-018 §7's folder, written and read back: every part of a review the same, each kind of round, anchor, comment
//! and resolution a case; what isn't this format, or can't be known without, refused; `comments.md`'s lines atm can't
//! read kept where they were.

use atm_common::review::{ChainId, CommentId};
use atm_vcs::fake::id;
use atm_vcs::{LineNumber, LineOrigin};

use super::comments::UnreadableLine;
use super::*;
use crate::code_review::{
    Anchor, Chain, ChainPlace, Comment, CommentContent, CommentKind, CommentState, FileVersion,
    LivePosition, Resolution, RoundContent, Snippet,
};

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

/// `round`, its version `version`
fn with_version(mut round: Round, version: Box<dyn CodeVersion>) -> Round {
    round.content.version = version;
    round
}

/// A code review with every part this format writes: commit rounds and a stored change, chains of each anchor, a
/// snippet, replies, a resolution, a poke, drafts, a body with a line of a comment's shape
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
    code.restore_round(with_version(
        commit_round(3, "b"),
        Box::new(DiffCodeVersion {
            base: Some(CommitId::new(id("b"))),
            patch: Patch("diff --git a/w.rs b/w.rs\n".into()),
        }),
    ))
    .unwrap();
    let mut resolved = chain(
        "t1",
        origin("a", "src/app.rs", 40),
        1,
        comment(
            "c1",
            &ann(),
            10,
            "Why zero?\n\n- **x** · 2026-12-01T10:00:00Z · c9\nend",
        ),
    );
    resolved.place.snippet = Some(Snippet::new("let total = 0;\n\n// next"));
    resolved.replies = vec![
        comment("c2", &agent(), 11, "Fixed."),
        drafted(comment("c3", &ann(), 12, "Thanks, but")),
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
        3,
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
    let mut poke = chain("t4-2", Anchor::Review, 2, comment("c6", &ann(), 16, ""));
    poke.first.content.kind = CommentKind::Poke;
    for c in [resolved, live, file, poke] {
        code.add_chain(c).unwrap();
    }
    code
}

/// CR-7, as its folder names it
fn identity() -> ReviewIdentity {
    ReviewIdentity::numbered(ReviewId("0193a1b2-0000-7000-8000-00000000abcd".into()), 7)
}

fn record(review: ReviewModel) -> ReviewRecord {
    ReviewRecord {
        review,
        unread: Vec::new(),
    }
}

#[test]
fn a_code_review_reads_back_as_it_was_written() {
    let written = record(ReviewModel::Code(every_part()));
    let text = write(&written).unwrap();
    assert!(is_current(&text.review_md));
    assert_eq!(read(&text).unwrap(), written);
    let numbers: Vec<String> = text.rounds.iter().map(|r| r.number.to_string()).collect();
    assert_eq!(numbers, ["1", "2", "3"]);
    assert_eq!(
        text.rounds[0].diff, None,
        "a commit round has no stored change"
    );
    assert_eq!(
        text.rounds[2].diff.as_deref(),
        Some("diff --git a/w.rs b/w.rs\n")
    );
}

/// The files as people read them: the header's keys, a round's JSON (ADR §7), a chain with its hidden line, its
/// snippet, its box and its replies
#[test]
fn the_files_are_as_people_read_them() {
    let text = write(&record(ReviewModel::Code(every_part()))).unwrap();
    let header = text.review_md.split("+++").nth(1).unwrap();
    for key in [
        "format = 2\n",
        "status = \"changes_requested\"\n",
        "covers = [\"ATM-1\", \"T-002\"]\n",
        "references = [\"ATM-9\"]\n",
        "submodule = \"lib/core\"\n",
        &format!("baseline = \"{}\"\n", id("base")),
    ] {
        assert!(header.contains(key), "{key} in {header}");
    }
    assert!(text.review_md.ends_with("+++\n\nWhat to check\n\n- this\n"));
    let round: serde_json::Value = serde_json::from_str(&text.rounds[0].json).unwrap();
    assert_eq!(round["commit"], id("a").to_string());
    assert_eq!(round["version"], 1);
    assert_eq!(round["note"], "round 1\n\nmore");
    let stored: serde_json::Value = serde_json::from_str(&text.rounds[2].json).unwrap();
    assert_eq!(
        (stored.get("commit"), &stored["base"]),
        (None, &serde_json::json!(id("b").to_string()))
    );
    let first = text.comments_md.split("\n\n## ").next().unwrap();
    let expected = format!(
        "## src/app.rs:40 · round 1 · t1\n\
         <!-- chain {{\"anchor\":{{\"line\":{{\"commit\":\"{}\",\"path\":\"src/app.rs\",\"line\":40}}}},\"resolved\":{{\"by\":\"Ann\",\"at\":\"2026-12-01T10:13:00Z\"}}}} -->\n\
         > let total = 0;\n\
         >\n\
         > // next\n\
         \n\
         - [x] **Ann** · 2026-12-01T10:10:00Z · c1\n  Why zero?\n\n  \\- **x** · 2026-12-01T10:00:00Z · c9\n  end\n\
         \x20 - **claude:1** · 2026-12-01T10:11:00Z · c2\n    Fixed.\n\
         \x20 - [draft] **Ann** · 2026-12-01T10:12:00Z · c3\n    Thanks, but",
        id("a")
    );
    assert_eq!(first, expected);
    assert!(text.comments_md.contains("## w.rs:4 · round 3 · t2\n"));
    assert!(
        text.comments_md
            .contains("\"content\":\"if a --\\u003e b { <x\\u003e }\""),
        "no `-->` can close the hidden line: {}",
        text.comments_md
    );
    assert!(
        text.comments_md
            .contains("- [ ] [draft] **Ann** · 2026-12-01T10:14:00Z · c4\n")
    );
    assert!(
        text.comments_md
            .contains("## docs/plan.md · round 2 · t3\n")
    );
    assert!(
        text.comments_md
            .contains("## (the review) · round 2 · t4-2\n")
    );
    assert!(
        text.comments_md
            .contains("- [poke] **Ann** · 2026-12-01T10:16:00Z · c6\n")
    );
}

/// A code review of files reviewed whole starts from no files: no baseline written, and none read back
#[test]
fn a_review_of_files_reviewed_whole_starts_from_no_files() {
    let nothing = || {
        Box::new(DiffCodeVersion {
            base: None,
            patch: Patch::default(),
        })
    };
    let mut code =
        CodeReview::starting_at(identity(), data(Status::Approved), Vec::new(), nothing());
    code.restore_round(with_version(
        commit_round(1, "a"),
        Box::new(DiffCodeVersion {
            base: None,
            patch: Patch("diff --git a/doc.md b/doc.md\n".into()),
        }),
    ))
    .unwrap();
    let written = record(ReviewModel::Code(code));
    let text = write(&written).unwrap();
    assert!(!text.review_md.contains("baseline"));
    assert!(!text.rounds[0].json.contains("base"));
    assert_eq!(read(&text).unwrap(), written);
}

#[test]
fn a_live_review_reads_back_as_it_was_written() {
    let mut first = chain(
        "t1",
        Anchor::Live(LivePosition {
            path: path("f.rs"),
            line: LineNumber(2),
            content: "two".into(),
        }),
        1,
        comment("c1", &ann(), 10, "Here"),
    );
    first.replies = vec![comment("c2", &agent(), 11, "Yes")];
    let written = record(ReviewModel::Live(LiveReview {
        identity: identity(),
        data: data(Status::Live),
        baseline: CommitId::new(id("b")),
        chains: vec![
            first,
            chain(
                "t2",
                origin("a", "f.rs", 1),
                1,
                comment("c3", &ann(), 12, "Old"),
            ),
        ],
    }));
    let text = write(&written).unwrap();
    assert_eq!(text.rounds, []);
    assert!(text.comments_md.starts_with("## f.rs:2 · live · t1\n"));
    assert!(text.review_md.contains("\nkind = \"live\"\n"));
    assert_eq!(read(&text).unwrap(), written);
    // Closed, it is still a live review: its kind is the header's, not its status'
    let mut closed = written.clone();
    closed.data_mut().status = Status::Closed;
    assert_eq!(read(&write(&closed).unwrap()).unwrap(), closed);
}

#[test]
fn a_baseline_that_is_a_stored_change_isnt_written() {
    let code = CodeReview::starting_at(
        identity(),
        data(Status::Draft),
        Vec::new(),
        Box::new(DiffCodeVersion {
            base: Some(CommitId::new(id("a"))),
            patch: Patch("x".into()),
        }),
    );
    let error = write(&record(ReviewModel::Code(code))).unwrap_err();
    assert_eq!(
        error.to_string(),
        "a review that starts from a stored change can't be written"
    );
}

fn folder(review_md: &str, comments_md: &str, rounds: Vec<RoundFile>) -> FolderText {
    FolderText {
        review_md: review_md.to_owned(),
        comments_md: comments_md.to_owned(),
        rounds,
    }
}

fn header(extra: &str) -> String {
    format!(
        "+++\nformat = 2\nid = \"x\"\nnumber = 7\ntitle = \"T\"\nstatus = \"open\"\nreviewers = []\n{extra}created = 2026-12-01T10:00:00Z\nupdated = 2026-12-01T10:00:00Z\n+++\n"
    )
}

fn round_json(number: u32, json: &str, diff: Option<&str>) -> RoundFile {
    RoundFile {
        number: RoundNumber::new(number).unwrap(),
        json: json.to_owned(),
        diff: diff.map(str::to_owned),
    }
}

/// Refused, the review can't be known without it: an older atm's header (converted first), no header, a round that
/// names no commit and has no stored change, a commit that isn't a full ID, a live review with no baseline, a chain
/// made in a round the review hasn't, a task that is no task
#[test]
fn what_cant_be_known_is_refused() {
    let old = "+++\nid = \"x\"\nnumber = 7\ntitle = \"T\"\nstatus = \"open\"\ntasks = []\nreviewers = []\ncreated = 2026-12-01T10:00:00Z\nupdated = 2026-12-01T10:00:00Z\n+++\n";
    assert!(!is_current(old));
    assert!(!is_current("no header"));
    // An older atm's is told from one that is only broken, which isn't converted but named as it is
    assert!(is_older(old));
    assert!(!is_older("no header"));
    assert!(!is_older("+++\nnot = toml = here\n+++\n"));
    assert!(!is_older(&old.replace("+++\nid", "+++\nformat = 2\nid")));
    let round = |json: &str| round_json(1, json, None);
    let by = r#""note":"","by":"claude:1","at":"2026-12-01T10:00:00Z","version":1"#;
    let chain_in_round_2 = "## (the review) · round 2 · t1\n<!-- chain {\"anchor\":\"review\"} -->\n- [ ] **Ann** · 2026-12-01T10:00:00Z · c1\n";
    let cases = [
        (folder(old, "", Vec::new()), "missing field `format`"),
        (
            folder("no header", "", Vec::new()),
            "review.md doesn't start with its header (+++)",
        ),
        (
            folder(&header(""), "", vec![round(&format!("{{{by}}}"))]),
            "rounds/1.json names no commit, and rounds/1.diff isn't there",
        ),
        (
            folder(
                &header(""),
                "",
                vec![round(&format!("{{\"commit\":\"--all\",{by}}}"))],
            ),
            "rounds/1.json: \"--all\" isn't a commit's full ID",
        ),
        (
            folder(&header("baseline = \"HEAD\"\n"), "", Vec::new()),
            "review.md: \"HEAD\" isn't a commit's full ID",
        ),
        (
            folder(&header("kind = \"live\"\n"), "", Vec::new()),
            "a live review needs its baseline",
        ),
        (
            folder(&header(""), chain_in_round_2, Vec::new()),
            "CR-7: chain t1 is made in round 2, which it hasn't",
        ),
        (
            folder(&header("covers = [\"not a task\"]\n"), "", Vec::new()),
            "its covered task \"not a task\" is no task's key or ID",
        ),
    ];
    for (text, refusal) in cases {
        let error = read(&text).unwrap_err().to_string();
        assert!(error.contains(refusal), "{error:?} says {refusal:?}");
    }
    let format_3 = header("").replace("format = 2", "format = 3");
    assert!(
        read(&folder(&format_3, "", Vec::new()))
            .unwrap_err()
            .to_string()
            .contains("it is of format 3, not 2")
    );
}

/// The header as the merge driver takes it: its fields and summary, written back in atm's order; refused when it
/// isn't of this format, or its fields aren't a header's
#[test]
fn a_headers_fields_are_read_and_written_back_in_atms_order() {
    let text = "+++\nformat = 2\nid = \"x\"\nnumber = 7\ntitle = \"T\"\nstatus = \"open\"\ncovers = []\nreviewers = []\ncreated = 2026-12-01T10:00:00Z\nupdated = 2026-12-01T10:00:00Z\n+++\n\nThe summary.\n";
    let (fields, summary) = header_fields(text).unwrap();
    assert_eq!(with_fields(fields, &summary).unwrap(), text);
    // In another order, as a person may have written it: written back in atm's
    let text = format!("{}\nThe summary.\n", header("covers = []\n"));
    let (mut fields, summary) = header_fields(&text).unwrap();
    assert_eq!(summary, "The summary.");
    assert_eq!(updated_of(&fields), Some(at(0)));
    let written = with_fields(fields.clone(), &summary).unwrap();
    assert!(
        written.contains("status = \"open\"\ncovers = []\nreviewers = []\n"),
        "{written}"
    );
    let format_3 = header("").replace("format = 2", "format = 3");
    assert!(
        header_fields(&format_3)
            .unwrap_err()
            .to_string()
            .contains("it is of format 3, not 2")
    );
    assert!(header_fields("no header").is_err());
    assert!(header_fields("+++\nnot = toml = here\n+++\n").is_err());
    fields.insert("number".into(), toml::Value::String("seven".into()));
    assert_eq!(updated_of(&fields), None);
    assert!(with_fields(fields, "").is_err());
}

/// What atm can't read in `comments.md` is kept where it was and written back there: text at the top, a heading
/// with no hidden line (and its lines), a second first comment, a comment whose time isn't one, a heading atm didn't
/// write
#[test]
fn comments_atm_cant_read_are_kept_where_they_were() {
    let text = "\
A note at the top

## (the review) · round 1 · t1
<!-- chain {\"anchor\":\"review\"} -->
- [ ] **Ann** · 2026-12-01T10:00:00Z · c1
  Hello
- [ ] **Bob** · 2026-12-01T10:01:00Z · c2
  - **Ann** · yesterday · c3
not indented

## f.rs:1 · round 1 · t2
- [ ] **Ann** · 2026-12-01T10:00:00Z · c4

## My own heading
- stuff
";
    let file = comments::read(text);
    let ids: Vec<&str> = file.chains.iter().map(|c| c.id.0.as_str()).collect();
    assert_eq!(ids, ["t1"]);
    assert_eq!(file.chains[0].first.content.body.as_str(), "Hello");
    assert_eq!(file.chains[0].replies, []);
    let kept: Vec<(Option<&str>, usize)> = file
        .unread
        .iter()
        .map(|u| (u.after.as_ref().map(|c| c.0.as_str()), u.line))
        .collect();
    assert_eq!(
        kept,
        [
            (None, 1),
            (Some("t1"), 7),
            (Some("t1"), 8),
            (Some("t1"), 9),
            (Some("t1"), 11),
            (Some("t1"), 12),
            (Some("t1"), 13),
            (Some("t1"), 14),
            (Some("t1"), 15),
        ]
    );
    assert_eq!(
        file.problems()[0],
        "comments.md line 1: not a comment atm can read: A note at the top"
    );
    let rewritten = comments::write(&file.chains, &file.unread, false);
    assert!(rewritten.starts_with("A note at the top\n\n## (the review) · round 1 · t1\n"));
    assert!(rewritten.ends_with("  Hello\n- [ ] **Bob** · 2026-12-01T10:01:00Z · c2\n  - **Ann** · yesterday · c3\nnot indented\n## f.rs:1 · round 1 · t2\n- [ ] **Ann** · 2026-12-01T10:00:00Z · c4\n\n## My own heading\n- stuff\n"));
    let again = comments::read(&rewritten);
    assert_eq!(again.chains, file.chains, "read back the same");
    assert_eq!(again.unread.len(), file.unread.len());
}

/// A record's kept lines are written back with the review
#[test]
fn a_records_kept_lines_are_written_back() {
    let mut written = record(ReviewModel::Code(every_part()));
    written.unread = vec![UnreadableLine {
        after: Some(ChainId("t3".into())),
        line: 1,
        text: "kept".into(),
    }];
    let text = write(&written).unwrap();
    assert!(
        text.comments_md
            .contains("The whole file\nkept\n\n## (the review)")
    );
}

#[test]
fn an_empty_review_has_an_empty_comments_file() {
    let code = CodeReview::starting_at(
        identity(),
        ReviewData {
            summary: Markdown::new(""),
            ..data(Status::Draft)
        },
        Vec::new(),
        Box::new(CommitCodeVersion {
            commit: CommitId::new(id("a")),
        }),
    );
    let written = record(ReviewModel::Code(code));
    let text = write(&written).unwrap();
    assert_eq!(text.comments_md, "");
    assert!(text.review_md.ends_with("+++\n"));
    assert_eq!(read(&text).unwrap(), written);
}
