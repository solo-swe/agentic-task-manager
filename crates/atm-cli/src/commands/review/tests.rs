//! The review commands' options read: lines, a timeout, a status, and a text given or read from a file in a test's
//! own folder; then the commands, on a project keeping its reviews in memory (its state folder the test's own): a
//! review read, talked in, drafted on and decided, and what each refuses. What makes a round reads git (`create`,
//! `live`, `round`, a round's diff), and the list reads every working copy's folder: the CLI suite has those.

use atm_common::test_dir::TestDir;
use serde_json::{Value, json};

use super::super::test_project::{
    AGENT, DRY, JSON, PERSON, TEXT, command, folder_with_review, printed,
};
use super::*;

fn review(f: &mut WorkingFolder, words: &[&str], ctx: Context) -> Result<String> {
    run(command::<ReviewCommand>(words), ctx, f)?;
    Ok(printed())
}

/// `words`, run as `who`
fn as_who(f: &mut WorkingFolder, words: &[&str], who: &str, ctx: Context) -> Result<String> {
    let mut line = words.to_vec();
    line.extend(["--agent", who]);
    review(f, &line, ctx)
}

#[test]
fn a_review_shows_its_header_summary_rounds_and_chains() {
    let dir = TestDir::new();
    let mut f = folder_with_review(&dir);
    assert_eq!(
        review(&mut f, &["show", "CR-1"], TEXT).unwrap(),
        format!(
            "CR-1 · waiting · The change · T-1\n  by {AGENT} · decided by {PERSON} · opened {NOW}\n\n  What it \
             does.\n\n  round 1 · at bbbbbbb · 0 file(s) · {AGENT} · {NOW}\n  0 chain(s), 0 open\n",
            NOW = super::super::test_project::NOW
        )
    );
    let shown: Value =
        serde_json::from_str(&review(&mut f, &["show", "CR-1"], JSON).unwrap()).unwrap();
    assert_eq!(shown["header"]["title"], json!("The change"));
    assert!(review(&mut f, &["show", "CR-9"], TEXT).is_err());
    assert_eq!(
        review(&mut f, &["comments", "CR-1"], TEXT).unwrap(),
        "CR-1: no comments\n"
    );
    assert_eq!(
        review(&mut f, &["comments", "CR-1", "--open"], TEXT).unwrap(),
        "CR-1: no comments open\n"
    );
}

#[test]
fn a_comment_is_replied_to_edited_resolved_and_reopened() {
    let dir = TestDir::new();
    let mut f = folder_with_review(&dir);
    let said = as_who(
        &mut f,
        &["comment", "CR-1", "--body", "Why this?"],
        PERSON,
        TEXT,
    )
    .unwrap();
    let id = said
        .trim_end()
        .strip_prefix("CR-1: ")
        .unwrap_or_else(|| panic!("{said}"))
        .to_string();
    let replied = review(&mut f, &["reply", "CR-1", &id, "--body", "Because."], TEXT).unwrap();
    assert!(
        replied.starts_with("CR-1: ") && replied.ends_with(&format!(", in reply to {id}\n")),
        "{replied}"
    );
    assert_eq!(
        as_who(
            &mut f,
            &["edit", "CR-1", &id, "--body", "Why this, here?"],
            PERSON,
            TEXT
        )
        .unwrap(),
        format!("CR-1: {id} changed\n")
    );
    assert_eq!(
        as_who(&mut f, &["resolve", "CR-1", &id], PERSON, TEXT).unwrap(),
        format!("CR-1: {id} resolved\n")
    );
    assert_eq!(
        review(&mut f, &["comments", "CR-1", "--open"], TEXT).unwrap(),
        "CR-1: no comments open\n"
    );
    assert_eq!(
        as_who(&mut f, &["resolve", "CR-1", &id, "--reopen"], PERSON, JSON).unwrap(),
        format!(
            "{}\n",
            serde_json::to_string_pretty(
                &json!({"review": "CR-1", "comment": id, "resolved": false})
            )
            .unwrap()
        )
    );
    let chains = review(&mut f, &["comments", "CR-1"], TEXT).unwrap();
    assert!(
        chains.contains("Why this, here?") && chains.contains("Because."),
        "{chains}"
    );
    let shown = review(&mut f, &["show", "CR-1"], TEXT).unwrap();
    assert!(shown.ends_with("  1 chain(s), 1 open\n"), "{shown}");
}

#[test]
fn each_move_in_a_review_finds_it_first_so_a_dry_run_refuses_an_unknown_one() {
    let dir = TestDir::new();
    let mut f = folder_with_review(&dir);
    for (words, would) in [
        (vec!["comment", "CR-1", "--body", "x"], "comment on CR-1"),
        (vec!["poke", "CR-1"], "poke CR-1"),
        (
            vec!["reply", "CR-1", "c1", "--body", "x"],
            "reply to c1 in CR-1",
        ),
        (vec!["edit", "CR-1", "c1", "--body", "x"], "edit c1 in CR-1"),
        (vec!["resolve", "CR-1", "c1"], "resolve c1 in CR-1"),
        (
            vec!["resolve", "CR-1", "c1", "--reopen"],
            "reopen c1 in CR-1",
        ),
        (vec!["submit", "CR-1", "--approve"], "submit on CR-1"),
        (vec!["close", "CR-1", "--reason", "r"], "close CR-1"),
        (vec!["reopen", "CR-1", "--reason", "r"], "reopen CR-1"),
    ] {
        assert_eq!(
            review(&mut f, &words, DRY).unwrap(),
            format!("[dry-run] would {would}\n"),
            "{words:?}"
        );
        let mut unknown = words.clone();
        unknown[1] = "CR-9";
        assert!(review(&mut f, &unknown, DRY).is_err(), "{unknown:?}");
    }
    // A comment the review has none of: refused, the review found
    for words in [
        vec!["reply", "CR-1", "c99", "--body", "x"],
        vec!["edit", "CR-1", "c99", "--body", "x"],
        vec!["resolve", "CR-1", "c99"],
    ] {
        assert!(review(&mut f, &words, TEXT).is_err(), "{words:?}");
    }
    assert_eq!(
        review(&mut f, &["tasks", "CR-1", "--add", "T-2"], DRY).unwrap(),
        "[dry-run] would change CR-1's tasks\n"
    );
    assert!(
        review(&mut f, &["show", "CR-1"], TEXT)
            .unwrap()
            .ends_with("  0 chain(s), 0 open\n")
    );
}

#[test]
fn a_person_s_poke_is_said_with_its_id_and_an_agent_s_refused() {
    let dir = TestDir::new();
    let mut f = folder_with_review(&dir);
    let poked = as_who(
        &mut f,
        &["poke", "CR-1", "--body", "Still there?"],
        PERSON,
        TEXT,
    )
    .unwrap();
    assert!(poked.starts_with("CR-1: poked ("), "{poked}");
    let poked: Value =
        serde_json::from_str(&as_who(&mut f, &["poke", "CR-1"], PERSON, JSON).unwrap()).unwrap();
    assert_eq!(poked["review"], json!("CR-1"));
    assert!(review(&mut f, &["poke", "CR-1"], TEXT).is_err());
}

#[test]
fn a_review_names_more_tasks_or_fewer() {
    let dir = TestDir::new();
    let mut f = folder_with_review(&dir);
    assert_eq!(
        review(&mut f, &["tasks", "CR-1", "--add", "T-2"], TEXT).unwrap(),
        "CR-1: T-1, T-2\n"
    );
    let header: Value =
        serde_json::from_str(&review(&mut f, &["tasks", "CR-1", "--remove", "T-1"], JSON).unwrap())
            .unwrap();
    assert_eq!(header["tasks"], json!(["T-2"]));
    assert_eq!(
        review(&mut f, &["tasks", "CR-1", "--remove", "T-2"], TEXT).unwrap(),
        "CR-1: no tasks\n"
    );
}

/// The text of `answer`, as JSON
fn answer(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{e}: {text}"))
}

/// Each move in a review answers with JSON: the comment, the reply and what it answers, the comment edited, the
/// comment resolved
#[test]
fn each_move_in_a_review_answers_as_json() {
    let dir = TestDir::new();
    let mut f = folder_with_review(&dir);
    let commented = as_who(&mut f, &["comment", "CR-1", "--body", "Why?"], PERSON, JSON);
    let commented = answer(&commented.unwrap());
    let id = commented["comment"].as_str().unwrap().to_string();
    assert_eq!(commented, json!({"review": "CR-1", "comment": id}));
    let replied = answer(&review(&mut f, &["reply", "CR-1", &id, "--body", "So."], JSON).unwrap());
    assert_eq!(replied["reply_to"], json!(id));
    assert_eq!(replied["review"], json!("CR-1"));
    let edited = as_who(
        &mut f,
        &["edit", "CR-1", &id, "--body", "Why, here?"],
        PERSON,
        JSON,
    );
    assert_eq!(
        answer(&edited.unwrap()),
        json!({"review": "CR-1", "comment": id})
    );
    let resolved = as_who(&mut f, &["resolve", "CR-1", &id], PERSON, JSON);
    assert_eq!(answer(&resolved.unwrap())["resolved"], json!(true));
}

/// A draft is a reply to a comment, on a file, on lines of it, or on the review; each answers as JSON too
#[test]
fn a_draft_is_said_by_where_it_goes_and_answers_as_json() {
    let dir = TestDir::new();
    let mut f = folder_with_review(&dir);
    let commented = as_who(&mut f, &["comment", "CR-1", "--body", "Why?"], AGENT, TEXT).unwrap();
    let comment = commented
        .trim_end()
        .strip_prefix("CR-1: ")
        .unwrap()
        .to_string();
    let reply = [
        "draft",
        "add",
        "CR-1",
        "--reply-to",
        &comment,
        "--body",
        "Yes",
    ];
    let drafted = answer(&as_who(&mut f, &reply, PERSON, JSON).unwrap());
    let draft = drafted["id"].as_str().unwrap().to_string();
    let on_file = [
        "draft", "add", "CR-1", "--file", "src/a.rs", "--body", "Here",
    ];
    as_who(&mut f, &on_file, PERSON, TEXT).unwrap();
    let listed = as_who(&mut f, &["draft", "list", "CR-1"], PERSON, TEXT).unwrap();
    assert!(
        listed.contains(&format!("{draft} (reply to {comment}): Yes\n")),
        "{listed}"
    );
    assert!(listed.ends_with(" (src/a.rs): Here\n"), "{listed}");
    let edit = ["draft", "edit", "CR-1", &draft, "--body", "No"];
    assert_eq!(
        answer(&as_who(&mut f, &edit, PERSON, JSON).unwrap())["body"],
        json!("No")
    );
    let removed = as_who(&mut f, &["draft", "remove", "CR-1", &draft], PERSON, JSON).unwrap();
    assert_eq!(
        answer(&removed),
        json!({"review": "CR-1", "draft": draft, "removed": true})
    );
}

#[test]
fn a_person_s_drafts_are_added_listed_changed_and_removed() {
    let dir = TestDir::new();
    let mut f = folder_with_review(&dir);
    assert_eq!(
        as_who(&mut f, &["draft", "list", "CR-1"], PERSON, TEXT).unwrap(),
        "CR-1: no drafts\n"
    );
    let added = as_who(
        &mut f,
        &[
            "draft",
            "add",
            "CR-1",
            "--file",
            "src/a.rs",
            "--lines",
            "3-4",
            // Its two lines: a chain spans as many lines as it quotes
            "--quote",
            "let a = 1;\nlet b = 2;",
            "--body",
            "Rename\nthis",
        ],
        PERSON,
        TEXT,
    )
    .unwrap();
    assert!(
        added.starts_with("CR-1: drafted ") && added.ends_with(" (src/a.rs:3-4): Rename this\n"),
        "{added}"
    );
    let id = added["CR-1: drafted ".len()..]
        .split(' ')
        .next()
        .unwrap()
        .to_string();
    as_who(
        &mut f,
        &["draft", "add", "CR-1", "--body", "Overall fine"],
        PERSON,
        TEXT,
    )
    .unwrap();
    let listed = as_who(&mut f, &["draft", "list", "CR-1"], PERSON, TEXT).unwrap();
    assert_eq!(listed.lines().count(), 2, "{listed}");
    assert!(
        listed.ends_with(" (the review): Overall fine\n"),
        "{listed}"
    );
    assert_eq!(
        as_who(
            &mut f,
            &["draft", "edit", "CR-1", &id, "--body", "Rename it"],
            PERSON,
            TEXT
        )
        .unwrap(),
        format!("CR-1: changed {id} (src/a.rs:3-4): Rename it\n")
    );
    assert_eq!(
        as_who(&mut f, &["draft", "remove", "CR-1", &id], PERSON, TEXT).unwrap(),
        format!("CR-1: removed {id}\n")
    );
    for (words, would) in [
        (vec!["draft", "add", "CR-1", "--body", "x"], "draft on CR-1"),
        (
            vec!["draft", "edit", "CR-1", "d9", "--body", "x"],
            "change d9 on CR-1",
        ),
        (vec!["draft", "remove", "CR-1", "d9"], "remove d9 from CR-1"),
    ] {
        assert_eq!(
            as_who(&mut f, &words, PERSON, DRY).unwrap(),
            format!("[dry-run] would {would}\n")
        );
    }
    let drafts: Value =
        serde_json::from_str(&as_who(&mut f, &["draft", "list", "CR-1"], PERSON, JSON).unwrap())
            .unwrap();
    assert_eq!(
        drafts["drafts"].as_array().map(Vec::len),
        Some(1),
        "{drafts}"
    );
}

#[test]
fn a_person_approves_or_sends_back_and_an_agent_s_own_review_is_refused() {
    let dir = TestDir::new();
    let mut f = folder_with_review(&dir);
    assert_eq!(
        review(&mut f, &["submit", "CR-1"], TEXT)
            .unwrap_err()
            .to_string(),
        "submit with --approve, --request-changes or --comment"
    );
    assert!(review(&mut f, &["submit", "CR-1", "--approve"], TEXT).is_err());
    assert_eq!(
        as_who(
            &mut f,
            &["submit", "CR-1", "--request-changes", "--body", "Tests?"],
            PERSON,
            TEXT
        )
        .unwrap(),
        "CR-1 · changes requested · The change · T-1\n"
    );
    // The request's text is a comment of its own: approving waits until it is resolved (ATM-1135)
    let refused = as_who(&mut f, &["submit", "CR-1", "--approve"], PERSON, JSON)
        .unwrap_err()
        .to_string();
    assert_eq!(
        refused,
        "CR-1 can't be approved while comments are open: c1"
    );
    as_who(&mut f, &["resolve", "CR-1", "c1"], PERSON, TEXT).unwrap();
    let header: Value = serde_json::from_str(
        &as_who(&mut f, &["submit", "CR-1", "--approve"], PERSON, JSON).unwrap(),
    )
    .unwrap();
    assert_eq!(header["status"], json!("approved"));
    assert!(
        review(&mut f, &["show", "CR-1"], TEXT)
            .unwrap()
            .ends_with("  1 chain(s), 0 open\n")
    );
}

#[test]
fn a_review_closed_with_a_reason_says_so() {
    let dir = TestDir::new();
    let mut f = folder_with_review(&dir);
    assert_eq!(
        as_who(
            &mut f,
            &["close", "CR-1", "--reason", "superseded"],
            PERSON,
            TEXT
        )
        .unwrap(),
        "CR-1 · closed · The change · T-1\n"
    );
    let header: Value =
        serde_json::from_str(&review(&mut f, &["show", "CR-1"], JSON).unwrap()).unwrap();
    assert_eq!(header["header"]["status"], json!("closed"));
}

/// A comment sent as a decision leaves the review as it was; closed with JSON, the review's header is printed
#[test]
fn a_comment_decision_keeps_the_review_waiting_and_a_close_answers_as_json() {
    let dir = TestDir::new();
    let mut f = folder_with_review(&dir);
    let sent = ["submit", "CR-1", "--comment", "--body", "A look so far."];
    assert_eq!(
        as_who(&mut f, &sent, PERSON, TEXT).unwrap(),
        "CR-1 · waiting · The change · T-1\n"
    );
    let closed = as_who(&mut f, &["close", "CR-1", "--reason", "gone"], PERSON, JSON).unwrap();
    assert_eq!(answer(&closed)["status"], json!("closed"));
}

/// ATM-1111: a person reopens an ended review with why, and it waits again; an agent is refused, and a review that
/// hasn't ended can't be reopened
#[test]
fn a_person_reopens_an_ended_review_and_an_agent_is_pointed_to_a_round() {
    let dir = TestDir::new();
    let mut f = folder_with_review(&dir);
    let again = ["reopen", "CR-1", "--reason", "Another look."];
    let waiting = as_who(&mut f, &again, PERSON, TEXT).unwrap_err();
    assert!(
        waiting.to_string().contains("can't be reopened"),
        "{waiting}"
    );
    as_who(&mut f, &["close", "CR-1", "--reason", "gone"], PERSON, TEXT).unwrap();
    let by_agent = review(&mut f, &again, TEXT).unwrap_err();
    assert!(
        by_agent.to_string().contains("atm review round"),
        "{by_agent}"
    );
    assert_eq!(
        as_who(&mut f, &again, PERSON, TEXT).unwrap(),
        "CR-1 · waiting · The change · T-1\n"
    );
    let reopened: Value =
        serde_json::from_str(&review(&mut f, &["show", "CR-1"], JSON).unwrap()).unwrap();
    assert_eq!(reopened["header"]["status"], json!("waiting"));
    // With --json, its header
    as_who(&mut f, &["close", "CR-1", "--reason", "gone"], PERSON, TEXT).unwrap();
    let header = as_who(&mut f, &again, PERSON, JSON).unwrap();
    assert_eq!(answer(&header)["status"], json!("waiting"));
}

/// With nothing said: what it lists once something was is `listen/tests.rs`'s
#[test]
fn an_agent_s_inbox_of_the_reviews_with_nothing_new_says_so_or_prints_nothing_as_json() {
    let dir = TestDir::new();
    let mut f = folder_with_review(&dir);
    assert_eq!(
        review(&mut f, &["inbox", "--peek"], TEXT).unwrap(),
        "Nothing unread about your work.\n"
    );
    assert_eq!(review(&mut f, &["inbox"], JSON).unwrap(), "");
    assert_eq!(
        review(&mut f, &["inbox"], TEXT).unwrap(),
        "Nothing unread about your work.\n"
    );
}

#[test]
fn lines_are_a_range_or_one_line_counted_from_one() {
    for (given, expected) in [("2", (2, 2)), ("3-7", (3, 7)), ("5-5", (5, 5))] {
        assert_eq!(parse_lines(given).unwrap(), expected, "{given}");
    }
    for bad in ["", "0", "0-3", "7-3", "a", "1-b", "-3", "3-", "1-2-3", " 2"] {
        let e = parse_lines(bad).unwrap_err();
        assert_eq!(e.code(), 2, "{bad}");
        assert_eq!(e.to_string(), format!("--lines takes A-B or A, not {bad}"));
    }
}

#[test]
fn a_timeout_is_seconds_minutes_or_hours() {
    for (given, seconds) in [
        ("90s", 90.0),
        ("90", 90.0),
        ("30m", 1800.0),
        ("2h", 7200.0),
        ("1.5m", 90.0),
        ("0.5", 0.5),
    ] {
        assert_eq!(
            duration_of(given).unwrap(),
            std::time::Duration::from_secs_f64(seconds),
            "{given}"
        );
    }
    for bad in [
        "", "0", "0s", "-5m", "soon", "5d", "m", "NaN", "inf", "1e400", "1e20", "1e20h",
    ] {
        let e = duration_of(bad).unwrap_err();
        assert_eq!(e.code(), 2, "{bad}");
        assert!(e.to_string().starts_with("--timeout takes"), "{bad}: {e}");
    }
}

/// A watch's `--since` is a time; anything else is refused (exit code 2) and the watch never starts
#[test]
fn a_watch_since_is_a_time() {
    assert_eq!(
        listen::since_time("2026-10-24T18:00:00Z")
            .unwrap()
            .to_string(),
        "2026-10-24T18:00:00Z"
    );
    for bad in ["yesterday", "", "2026-10-24"] {
        let e = listen::since_time(bad).unwrap_err();
        assert_eq!(e.code(), 2, "{bad}");
        assert_eq!(
            e.to_string(),
            format!("--since needs a time like 2026-10-24T18:00:00Z, not {bad}")
        );
    }
}

#[test]
fn a_status_is_one_of_the_reviews() {
    for name in [
        "draft",
        "waiting",
        "live",
        "changes_requested",
        "approved",
        "closed",
    ] {
        let named: Vec<&str> = status_of(name).unwrap().iter().map(|s| s.name()).collect();
        assert_eq!(named, [name]);
    }
    // Open: every review not decided yet (ATM-613)
    assert_eq!(status_of("open").unwrap(), Status::OPEN);
    for bad in ["", "Open", "changes-requested", "merged"] {
        assert_eq!(status_of(bad).unwrap_err().code(), 2, "{bad}");
    }
}

#[test]
fn a_text_is_given_or_read_and_never_empty() {
    let test_dir = TestDir::new();
    test_dir.with_file("body.md", "From the file.\n");
    test_dir.with_file("blank.md", " \n\t\n");
    let dir = test_dir.path();
    let body = |text: Option<&str>, file: Option<&str>| Body {
        body: text.map(String::from),
        body_file: file.map(String::from),
    };
    assert_eq!(text_of(body(Some("Given"), None), dir).unwrap(), "Given");
    assert_eq!(
        text_of(body(None, Some("body.md")), dir).unwrap(),
        "From the file.\n"
    );
    // [body, expected code, the message's start]
    for (given, code, says) in [
        (
            body(None, None),
            2,
            "give the text with --body or --body-file",
        ),
        (body(Some(""), None), 2, "the text is empty"),
        (body(Some("  \n"), None), 2, "the text is empty"),
        (body(None, Some("blank.md")), 2, "the text is empty"),
        // A file that can't be used is a usage error, as every --*-file option says it (ATM-662)
        (
            body(None, Some("gone.md")),
            2,
            "--body-file gone.md: can't read it",
        ),
    ] {
        let e = text_of(given, dir).unwrap_err();
        assert_eq!(e.code(), code, "{says}");
        assert!(e.to_string().starts_with(says), "{e}");
    }
}
