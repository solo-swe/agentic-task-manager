//! `atm inbox` on a project in memory: each move and what it prints, the list and an item in full, the refusals, and
//! how an item names its project. Another registered project's inbox is opened from its folder: here, only refused
//! (the test's state folder has no registry); the CLI suite has the rest.

use atm_common::{ProjectReference, Result};
use serde_json::{Value, json};

use atm_common::test_dir::TestDir;

use super::super::test_project::{
    DRY, JSON, TEXT, command, folder_in, folder_on, folder_with_inbox, printed, two_projects,
};
use super::{InboxCommand, item_and_project, run};
use crate::commands::{Context, WorkingFolder};

const PERSON: &str = "Hakan Serce";

fn inbox(f: &mut WorkingFolder, words: &[&str], ctx: Context) -> Result<String> {
    run(command::<InboxCommand>(words), ctx, f)?;
    Ok(printed())
}

fn item(id: &str, state: &str, text: &str) -> Value {
    json!({
        "id": id, "text": text, "state": state,
        "created_at": "2026-01-01T09:00:00Z", "created_by": PERSON, "updated_at": "2026-01-01T09:00:00Z",
    })
}

fn with_items() -> WorkingFolder<'static> {
    let mut discarded = item("IN-2", "discarded", "Dark mode\nfor the board");
    discarded["reason"] = json!("not now");
    discarded["decided_at"] = json!("2026-01-01T10:00:00Z");
    discarded["decided_by"] = json!(PERSON);
    folder_with_inbox(
        json!([{"id": "T-1", "name": "One", "status": "todo", "type": "feature"}]),
        json!([item("IN-1", "created", "Faster search"), discarded]),
        json!({}),
    )
}

#[test]
fn a_person_adds_an_item_and_an_agent_is_refused() {
    let mut f = with_items();
    assert_eq!(
        inbox(
            &mut f,
            &["add", "Export as CSV\nwith headers", "--agent", PERSON],
            TEXT
        )
        .unwrap(),
        "IN-3: added · Export as CSV\n"
    );
    assert!(inbox(&mut f, &["add", "From an agent"], TEXT).is_err());
    assert_eq!(printed(), "");
    let added: Value =
        serde_json::from_str(&inbox(&mut f, &["add", "Another", "--agent", PERSON], JSON).unwrap())
            .unwrap();
    assert_eq!(added["text"], json!("Another"));
}

#[test]
fn an_item_s_text_is_given_or_read_from_a_file_and_a_dry_run_adds_nothing() {
    let dir = TestDir::new();
    dir.with_file("note.md", "From a file");
    let mut f = folder_in(&dir, json!([]));
    assert_eq!(
        inbox(&mut f, &["add", "--agent", PERSON], TEXT)
            .unwrap_err()
            .to_string(),
        "give the text, or --text-file with it"
    );
    assert_eq!(
        inbox(&mut f, &["add", "x", "--agent", PERSON], DRY).unwrap(),
        "[dry-run] would add an item to the inbox\n"
    );
    assert_eq!(
        inbox(
            &mut f,
            &["add", "--text-file", "note.md", "--agent", PERSON],
            TEXT
        )
        .unwrap(),
        "IN-1: added · From a file\n"
    );
}

#[test]
fn the_list_is_the_open_items_and_their_count_by_state() {
    let mut f = with_items();
    assert_eq!(
        inbox(&mut f, &["list"], TEXT).unwrap(),
        "IN-1  created  Faster search\n2 items in the inbox: 1 open, 1 discarded, 0 injected\n"
    );
    let all = inbox(&mut f, &["list", "--state", "discarded"], TEXT).unwrap();
    assert!(
        all.starts_with("IN-2  discarded  Dark mode · not now\n"),
        "{all}"
    );
    let listed: Value = serde_json::from_str(&inbox(&mut f, &["list"], JSON).unwrap()).unwrap();
    assert_eq!(
        (
            &listed["created"],
            &listed["discarded"],
            &listed["archived"]
        ),
        (&json!(1), &json!(1), &json!(false))
    );
    // Those the one asking added: none of the agent's
    let mine = inbox(&mut f, &["list", "--mine"], TEXT).unwrap();
    assert!(!mine.contains("IN-1  "), "{mine}");
    assert!(
        inbox(&mut f, &["list", "--mine", "--agent", PERSON], TEXT)
            .unwrap()
            .contains("IN-1  ")
    );
}

#[test]
fn an_item_in_full_says_who_made_and_decided_it_then_its_text() {
    let mut f = with_items();
    assert_eq!(
        inbox(&mut f, &["show", "IN-2"], TEXT).unwrap(),
        format!(
            "IN-2  discarded  Dark mode · not now\n  created 2026-01-01T09:00:00Z by {PERSON}\n  decided \
             2026-01-01T10:00:00Z by {PERSON}\n\n  Dark mode\n  for the board\n"
        )
    );
    let shown: Value =
        serde_json::from_str(&inbox(&mut f, &["show", "IN-1"], JSON).unwrap()).unwrap();
    assert_eq!(shown["text"], json!("Faster search"));
    assert!(inbox(&mut f, &["show", "IN-9"], TEXT).is_err());
}

#[test]
fn a_question_on_an_item_is_in_its_thread_and_its_line() {
    let mut f = with_items();
    let asked = inbox(
        &mut f,
        &["reply", "IN-1", "--question", "--body", "Which fields?"],
        TEXT,
    )
    .unwrap();
    assert!(
        asked.starts_with("IN-1: ") && asked.ends_with(" question\n"),
        "{asked}"
    );
    let listed = inbox(&mut f, &["list"], TEXT).unwrap();
    assert!(
        listed.starts_with("IN-1  created  Faster search · 1 question waiting on the requester\n"),
        "{listed}"
    );
    let shown = inbox(&mut f, &["show", "IN-1"], TEXT).unwrap();
    assert!(shown.contains("  question (open) · claude:a · "), "{shown}");
    assert!(shown.ends_with("\n      Which fields?\n"), "{shown}");
    assert_eq!(
        inbox(&mut f, &["reply", "IN-1", "--note"], TEXT)
            .unwrap_err()
            .to_string(),
        "give the reply's text: --body, or --body-file with it"
    );
    let dry = inbox(&mut f, &["reply", "IN-1", "--note", "--body", "x"], DRY).unwrap();
    assert_eq!(dry, "[dry-run] would reply on IN-1 (note)\n");
    // An item the inbox doesn't have: refused, nothing written
    assert!(inbox(&mut f, &["reply", "IN-9", "--note", "--body", "x"], TEXT).is_err());
}

#[test]
fn an_item_is_discarded_restored_edited_and_injected_each_said_in_a_line() {
    let mut f = with_items();
    let moves: [(&[&str], &str); 4] = [
        (
            &["edit", "IN-1", "Faster search, please"],
            "IN-1: text changed\n",
        ),
        (
            &["discard", "IN-1", "--reason", "duplicate"],
            "IN-1: discarded · duplicate\n",
        ),
        (&["restore", "IN-1"], "IN-1: open again\n"),
        (
            &["inject", "IN-1", "--task", "T-1", "--note", "made T-1"],
            "IN-1: injected → T-1\n",
        ),
    ];
    for (words, said) in moves {
        let mut line = words.to_vec();
        line.extend(["--agent", PERSON]);
        assert_eq!(inbox(&mut f, &line, TEXT).unwrap(), said, "{words:?}");
    }
    let listed = inbox(&mut f, &["list", "--state", "injected"], TEXT).unwrap();
    assert!(
        listed.starts_with("IN-1  injected  Faster search, please → T-1 (todo) · 1 reply\n"),
        "{listed}"
    );
}

#[test]
fn each_move_s_dry_run_says_it_and_moves_nothing() {
    let mut f = with_items();
    for (words, would) in [
        (vec!["edit", "IN-1", "x"], "change IN-1's text"),
        (vec!["discard", "IN-1", "--reason", "r"], "discard IN-1"),
        (vec!["restore", "IN-2"], "restore IN-2"),
        (
            vec!["inject", "IN-1", "--task", "T-1"],
            "record that IN-1 became T-1",
        ),
    ] {
        assert_eq!(
            inbox(&mut f, &words, DRY).unwrap(),
            format!("[dry-run] would {would}\n")
        );
    }
    assert!(
        inbox(&mut f, &["list"], TEXT)
            .unwrap()
            .starts_with("IN-1  created  Faster search\n")
    );
}

#[test]
fn another_project_s_inbox_is_refused_without_one_registered() {
    let mut f = with_items();
    assert!(inbox(&mut f, &["list", "--project", "WEB"], TEXT).is_err());
    assert!(inbox(&mut f, &["show", "WEB-IN-1"], TEXT).is_err());
    assert!(inbox(&mut f, &["add", "x", "--project", "WEB"], TEXT).is_err());
    assert!(
        inbox(
            &mut f,
            &["reply", "WEB:IN-1", "--answer", "r1", "--body", "x"],
            TEXT
        )
        .is_err()
    );
    assert_eq!(printed(), "");
}

/// An item left in another registered project's inbox (ATM-772): added there from here, by its key; its requester
/// sees it, the question asked there and where it came from, answers it, and lists what they left there
#[test]
fn an_item_left_in_another_projects_inbox_is_followed_from_here() {
    let atm = two_projects(
        json!({"project": "App", "key": "APP"}),
        json!({"project": "Web", "key": "WEB"}),
    );
    let mut here = folder_on(&atm, "p1", "claude:a");
    let added = inbox(&mut here, &["add", "Login fails", "--project", "WEB"], TEXT).unwrap();
    // A project is named by its key
    assert_eq!(added, "WEB-IN-1: added to WEB's inbox · Login fails\n");
    let mut there = folder_on(&atm, "p2", PERSON);
    inbox(
        &mut there,
        &["reply", "IN-1", "--question", "--body", "Which browser?"],
        TEXT,
    )
    .unwrap();
    let shown = inbox(&mut here, &["show", "WEB-IN-1"], TEXT).unwrap();
    assert!(
        shown.contains("  created 2026-01-02T03:04:05Z by claude:a, from APP\n"),
        "{shown}"
    );
    assert!(
        shown.contains(&format!("  r1  question (open) · {PERSON} · ")),
        "{shown}"
    );
    let answered = inbox(
        &mut here,
        &["reply", "WEB:IN-1", "--answer", "r1", "--body", "Firefox"],
        TEXT,
    )
    .unwrap();
    // Named by the item alone, as it was given after the project
    assert_eq!(answered, "IN-1: r2 answers r1\n");
    // Opened again there, as a command run there would
    let shown = inbox(&mut folder_on(&atm, "p2", PERSON), &["show", "IN-1"], TEXT).unwrap();
    assert!(
        shown.contains("  r2  answer to r1 · claude:a, from APP · "),
        "{shown}"
    );
    let mine = inbox(&mut here, &["list", "--project", "WEB", "--mine"], TEXT).unwrap();
    assert!(
        mine.starts_with("WEB-IN-1  created  Login fails · 2 replies\n"),
        "{mine}"
    );
    // As JSON, the item added with its project
    let added = inbox(&mut here, &["add", "Logout too", "--project", "WEB"], JSON).unwrap();
    let item: Value = serde_json::from_str(&added).unwrap();
    assert_eq!(
        (&item["id"], &item["project"]),
        (&json!("IN-2"), &json!("WEB"))
    );
}

/// An injected item shows each task it became, with its status, or that it is gone
#[test]
fn an_injected_items_tasks_are_shown_with_their_states() {
    let mut f = with_items();
    let line = ["inject", "IN-1", "--task", "T-1", "--agent", PERSON];
    inbox(&mut f, &line, TEXT).unwrap();
    let shown = inbox(&mut f, &["show", "IN-1"], TEXT).unwrap();
    assert!(shown.contains("\n  T-1  todo  One\n"), "{shown}");
    let decided = inbox(&mut f, &["show", "IN-2"], TEXT).unwrap();
    assert!(
        decided.contains(&format!("  decided 2026-01-01T10:00:00Z by {PERSON}\n")),
        "{decided}"
    );
}

/// A task an injected item became that is gone is said not found, in its line and in full; a reply of no kind
/// (an older atm's) is shown without one
#[test]
fn a_task_gone_is_said_not_found_and_a_reply_of_no_kind_is_shown() {
    let mut injected = item("IN-1", "injected", "Faster search");
    injected["tasks"] = json!(["T-9"]);
    injected["decided_at"] = json!("2026-01-01T10:00:00Z");
    injected["decided_by"] = json!(PERSON);
    injected["replies"] =
        json!([{"id": "r1", "by": PERSON, "at": "2026-01-01T11:00:00Z", "body": "Seen"}]);
    let mut f = folder_with_inbox(json!([]), json!([injected]), json!({}));
    let listed = inbox(&mut f, &["list", "--state", "injected"], TEXT).unwrap();
    assert!(
        listed.starts_with("IN-1  injected  Faster search → T-9 (not found) · 1 reply\n"),
        "{listed}"
    );
    let shown = inbox(&mut f, &["show", "IN-1"], TEXT).unwrap();
    assert!(shown.contains("\n  T-9  not found\n"), "{shown}");
    assert!(
        shown.contains(&format!(
            "\n  r1   · {PERSON} · 2026-01-01T11:00:00Z\n      Seen\n"
        )),
        "{shown}"
    );
}

/// A reply's body and an injection's note can come from a file; a reply as JSON is the reply made; an injection
/// refused by the inbox writes nothing
#[test]
fn a_reply_or_a_note_from_a_file_and_a_reply_as_json() {
    let dir = TestDir::new();
    dir.with_file("body.md", "From a file");
    let mut f = folder_in(
        &dir,
        json!([{"id": "T-1", "name": "One", "status": "todo", "type": "feature"}]),
    );
    inbox(&mut f, &["add", "An idea", "--agent", PERSON], TEXT).unwrap();
    let said = inbox(
        &mut f,
        &["reply", "IN-1", "--note", "--body-file", "body.md"],
        TEXT,
    )
    .unwrap();
    assert!(said.ends_with(" note\n"), "{said}");
    let reply: Value = serde_json::from_str(
        &inbox(&mut f, &["reply", "IN-1", "--note", "--body", "x"], JSON).unwrap(),
    )
    .unwrap();
    assert_eq!(reply["body"], json!("x"));
    let injected = [
        "inject",
        "IN-1",
        "--task",
        "T-1",
        "--note-file",
        "body.md",
        "--agent",
        PERSON,
    ];
    assert_eq!(
        inbox(&mut f, &injected, TEXT).unwrap(),
        "IN-1: injected → T-1\n"
    );
    assert!(
        inbox(
            &mut f,
            &["inject", "IN-1", "--task", "T-9", "--agent", PERSON],
            TEXT
        )
        .is_err()
    );
}

/// Adding to another project's inbox in a dry run names both projects and adds nothing
#[test]
fn adding_to_another_projects_inbox_in_a_dry_run_adds_nothing() {
    let atm = two_projects(
        json!({"project": "App", "key": "APP"}),
        json!({"project": "Web", "key": "WEB"}),
    );
    let mut here = folder_on(&atm, "p1", "claude:a");
    assert_eq!(
        inbox(&mut here, &["add", "Login fails", "--project", "WEB"], DRY).unwrap(),
        "[dry-run] would add an item to WEB's inbox, from APP\n"
    );
    let listed = inbox(&mut folder_on(&atm, "p2", PERSON), &["list"], TEXT).unwrap();
    assert!(listed.starts_with("0 items"), "{listed}");
}

#[test]
fn an_item_names_its_project_by_its_key_or_key_colon_id() {
    type ItemName<'a> = (&'a str, Option<&'a str>);
    let cases: [(&str, Option<&str>, Option<&str>, ItemName); 6] = [
        ("IN-3", None, Some("ATM"), ("IN-3", None)),
        ("ATM-IN-3", None, Some("ATM"), ("ATM-IN-3", None)),
        ("atm-IN-3", None, Some("ATM"), ("atm-IN-3", None)),
        ("LFB-IN-3", None, Some("ATM"), ("LFB-IN-3", Some("LFB"))),
        ("LFB:IN-3", None, Some("ATM"), ("IN-3", Some("LFB"))),
        ("IN-3", Some("LFB"), Some("ATM"), ("IN-3", Some("LFB"))),
    ];
    let key = |k: &str| atm_common::ProjectKey::parse(k).unwrap();
    for (item, project, here, named) in cases {
        let (id, reference, there) =
            item_and_project(item, project, here.map(key).as_ref()).unwrap();
        assert_eq!(reference.number, 3, "{item}");
        assert_eq!(
            (id, there.as_ref().map(ProjectReference::as_str)),
            named,
            "{item} {project:?}"
        );
    }
    assert_eq!(
        item_and_project("LFB-IN-3", Some("WEB"), Some(&key("ATM")))
            .unwrap_err()
            .to_string(),
        "LFB-IN-3 names the project LFB, and --project another: give one"
    );
}

#[test]
fn a_long_first_line_is_cut_at_80_characters() {
    let long = "x".repeat(90);
    let mut f = folder_with_inbox(
        json!([]),
        json!([item("IN-1", "created", &long)]),
        json!({}),
    );
    let listed = inbox(&mut f, &["list"], TEXT).unwrap();
    assert!(
        listed.starts_with(&format!("IN-1  created  {}…\n", "x".repeat(80))),
        "{listed}"
    );
}
