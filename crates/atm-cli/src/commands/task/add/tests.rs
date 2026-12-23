//! `atm task add` and `atm task note` on a project in memory: what they read beyond atm-lib (the files options name),
//! what they print, and that a refusal or a dry run writes nothing.

use atm_common::test_dir::TestDir;
use serde_json::{Value, json};

use super::super::super::test_project::{
    AGENT, DRY, JSON, TEXT, command, folder, folder_in, nowhere, printed, stored_tasks,
};
use super::super::{TaskCommand, run};
use crate::commands::{Context, WorkingFolder};

fn task(f: &mut WorkingFolder, words: &[&str], ctx: Context) -> atm_common::Result<String> {
    run(command::<TaskCommand>(words), ctx, f)?;
    Ok(printed())
}

fn with_components() -> WorkingFolder<'static> {
    folder(
        json!([]),
        json!([]),
        json!({"components": [{"id": "ui", "paths": ["dashboard/**"]}, {"id": "cli", "paths": ["crates/**"]}]}),
    )
}

fn stored(f: &mut WorkingFolder) -> Value {
    stored_tasks(f.project().unwrap())
}

#[test]
fn an_added_task_is_said_with_its_id_and_the_components_its_files_suggest() {
    let mut f = with_components();
    let out = task(
        &mut f,
        &[
            "add",
            "--name",
            "Page",
            "--type",
            "feature",
            "--file",
            "dashboard/a.ts",
            "--file",
            "crates/b.rs",
            "--component",
            "ui",
        ],
        TEXT,
    )
    .unwrap();
    let id = stored(&mut f)[0]["id"].as_str().unwrap().to_string();
    assert_eq!(
        out,
        format!(
            "Added {id} Page\n  {id}: its files suggest the component cli (atm task edit {id} --add-component cli)\n"
        )
    );
    assert_eq!(stored(&mut f)[0]["created_by"], json!(AGENT));
    let two = task(
        &mut f,
        &[
            "add",
            "--name",
            "Both",
            "--type",
            "feature",
            "--file",
            "dashboard/a.ts",
            "--file",
            "crates/b.rs",
        ],
        TEXT,
    )
    .unwrap();
    assert!(
        two.contains("suggest the components ui, cli (atm task edit"),
        "{two}"
    );
    assert!(
        two.ends_with("--add-component ui --add-component cli)\n"),
        "{two}"
    );
}

#[test]
fn components_auto_puts_the_task_in_them_and_nothing_is_suggested() {
    let mut f = with_components();
    let out = task(
        &mut f,
        &[
            "add",
            "--name",
            "Page",
            "--type",
            "feature",
            "--file",
            "dashboard/a.ts",
            "--components",
            "auto",
        ],
        TEXT,
    )
    .unwrap();
    assert_eq!(out.lines().count(), 1, "{out}");
    assert_eq!(stored(&mut f)[0]["components"], json!(["ui"]));
}

#[test]
fn an_added_task_as_json_is_the_task_stored_and_a_named_agent_adds_it() {
    let mut f = folder(json!([]), json!([]), json!({}));
    let added = task(
        &mut f,
        &[
            "add", "--name", "One", "--type", "feature", "--agent", "codex:b",
        ],
        JSON,
    )
    .unwrap();
    let added: Value = serde_json::from_str(&added).unwrap();
    assert_eq!(added, json!([stored(&mut f)[0].clone()]));
    assert_eq!(added[0]["created_by"], json!("codex:b"));
}

#[test]
fn a_dry_run_says_what_it_would_add_and_opens_no_project() {
    assert_eq!(
        task(&mut nowhere(), &["add", "--name", "One"], DRY).unwrap(),
        "[dry-run] would add task One\n"
    );
    assert_eq!(
        task(&mut nowhere(), &["add"], DRY).unwrap(),
        "[dry-run] would add task None\n"
    );
    assert_eq!(
        task(&mut nowhere(), &["add", "--json-file", "t.json"], DRY).unwrap(),
        "[dry-run] would add tasks from t.json\n"
    );
}

#[test]
fn both_descriptions_are_refused_before_anything_else() {
    let refused = task(
        &mut nowhere(),
        &[
            "add",
            "--name",
            "x",
            "--description",
            "a",
            "--description-file",
            "d.md",
        ],
        DRY,
    );
    assert_eq!(
        refused.unwrap_err().to_string(),
        "--description and --description-file can't both be given"
    );
    assert_eq!(printed(), "");
}

#[test]
fn the_description_and_the_tasks_are_read_from_the_files_the_options_name() {
    let dir = TestDir::new();
    dir.with_file("d.md", "From a file.");
    dir.with_file(
        "list.json",
        r#"[{"name": "A", "type": "feature"}, {"name": "B", "type": "bugfix"}]"#,
    );
    dir.with_file(
        "wrapped.json",
        r#"{"tasks": [{"name": "C", "type": "feature"}]}"#,
    );
    let mut f = folder_in(&dir, json!([]));
    task(
        &mut f,
        &[
            "add",
            "--name",
            "x",
            "--type",
            "feature",
            "--description-file",
            "d.md",
        ],
        TEXT,
    )
    .unwrap();
    task(&mut f, &["add", "--json-file", "list.json"], TEXT).unwrap();
    task(&mut f, &["add", "--json-file", "wrapped.json"], TEXT).unwrap();
    let tasks = stored(&mut f);
    assert_eq!(tasks[0]["description"], json!("From a file."));
    let names: Vec<&Value> = tasks
        .as_array()
        .unwrap()
        .iter()
        .map(|t| &t["name"])
        .collect();
    assert_eq!(names, [&json!("x"), &json!("A"), &json!("B"), &json!("C")]);
}

#[test]
fn a_json_file_that_isnt_a_list_of_tasks_is_refused_and_adds_nothing() {
    let dir = TestDir::new();
    dir.with_file("object.json", r#"{"name": "A"}"#);
    dir.with_file("strings.json", r#"["A"]"#);
    dir.with_file("broken.json", "[");
    let mut f = folder_in(&dir, json!([]));
    for file in ["object.json", "strings.json", "broken.json"] {
        assert_eq!(
            task(&mut f, &["add", "--json-file", file], TEXT)
                .unwrap_err()
                .to_string(),
            format!("{file}: expected a JSON list of tasks (or {{\"tasks\": [...]}})")
        );
    }
    assert!(task(&mut f, &["add", "--json-file", "missing.json"], TEXT).is_err());
    assert_eq!(stored(&mut f), json!([]));
}

/// An entry's field of the wrong type refuses the file, saying which, why and where in the file, a usage error; the
/// options' sprint and release are read as IDs, empty for none
#[test]
fn an_entry_of_the_wrong_type_or_an_option_that_isnt_an_id_is_refused_and_adds_nothing() {
    let dir = TestDir::new();
    dir.with_file(
        "bad.json",
        r#"[{"name": "A", "type": "feature"}, {"name": "B", "type": "feature", "files": ["a", 5]}]"#,
    );
    let mut f = folder_in(&dir, json!([]));
    let error = task(&mut f, &["add", "--json-file", "bad.json"], TEXT).unwrap_err();
    assert_eq!(
        (error.to_string(), error.code()),
        (
            "bad.json: files 5: expected a text at line 1 column 86".to_string(),
            2
        )
    );
    // The same in a file of {"tasks": [...]}
    dir.with_file(
        "listed.json",
        r#"{"tasks": [{"name": "B", "labels": [true]}]}"#,
    );
    assert_eq!(
        task(&mut f, &["add", "--json-file", "listed.json"], TEXT)
            .unwrap_err()
            .to_string(),
        "listed.json: labels true: expected a text at line 1 column 42"
    );
    for (option, value) in [
        ("--sprint", " S"),
        ("--release", "a b"),
        ("--component", "a b"),
    ] {
        let error = task(
            &mut f,
            &["add", "--name", "x", "--type", "feature", option, value],
            TEXT,
        )
        .unwrap_err();
        assert_eq!(error.code(), 2, "{option}: {error}");
    }
    assert_eq!(stored(&mut f), json!([]));
    task(
        &mut f,
        &[
            "add",
            "--name",
            "x",
            "--type",
            "feature",
            "--sprint",
            "",
            "--release",
            "",
        ],
        TEXT,
    )
    .unwrap();
    let added = &stored(&mut f)[0];
    assert!(added.get("sprint").is_none() && added.get("release").is_none());
}

/// A type or priority that can't be an ID is none of the project's, said with those there are, and adds nothing; a
/// description file that can't be read refuses the task
#[test]
fn a_type_or_priority_that_cant_be_one_is_said_with_those_there_are() {
    let dir = TestDir::new();
    let mut f = folder_in(&dir, json!([]));
    let unknown = |f: &mut WorkingFolder, type_: &str, priority: &str| {
        let words = [
            "add",
            "--name",
            "x",
            "--type",
            type_,
            "--priority",
            priority,
        ];
        task(f, &words, TEXT).unwrap_err().to_string()
    };
    let types = unknown(&mut f, "no such", "P1");
    assert!(
        types.starts_with("unknown type 'no such'; use one of feature, "),
        "{types}"
    );
    let priorities = unknown(&mut f, "feature", "no such");
    assert!(
        priorities.starts_with("unknown priority 'no such'; use one of P0, "),
        "{priorities}"
    );
    let missing = [
        "add",
        "--name",
        "x",
        "--type",
        "feature",
        "--description-file",
        "d.md",
    ];
    assert!(task(&mut f, &missing, TEXT).is_err());
    assert_eq!(stored(&mut f), json!([]));
}

#[test]
fn a_note_is_added_by_its_writer_and_counted() {
    let mut f = folder(
        json!([{"id": "T-1", "status": "todo"}]),
        json!([]),
        json!({}),
    );
    assert_eq!(
        task(&mut f, &["note", "T-1", "first"], TEXT).unwrap(),
        "T-1: note added (1 in all)\n"
    );
    let note = task(
        &mut f,
        &["note", "T-1", "second", "--agent", "codex:b"],
        JSON,
    )
    .unwrap();
    let note: Value = serde_json::from_str(&note).unwrap();
    assert_eq!(note["text"], json!("second"));
    assert_eq!(note["by"], json!("codex:b"));
    assert_eq!(stored(&mut f)[0]["notes"].as_array().map(Vec::len), Some(2));
}

#[test]
fn a_note_s_dry_run_and_refusals_write_nothing() {
    let mut f = folder(
        json!([{"id": "T-1", "status": "todo"}]),
        json!([]),
        json!({}),
    );
    assert_eq!(
        task(&mut f, &["note", "T-1", "x"], DRY).unwrap(),
        "[dry-run] would add a note to T-1\n"
    );
    // An unknown task is refused by the dry run too
    assert!(task(&mut f, &["note", "T-9", "x"], DRY).is_err());
    let long = "x".repeat(20_001);
    assert!(task(&mut f, &["note", "T-1", &long], TEXT).is_err());
    assert_eq!(printed(), "");
    assert_eq!(stored(&mut f)[0].get("notes"), None);
}
