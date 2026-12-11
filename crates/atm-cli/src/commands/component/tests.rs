//! The component commands on a project in memory: what each prints, as text and as JSON, for each case it has; what a
//! refusal or a dry run leaves. Which tasks a label or a glob moves is atm-lib's to test.

use serde_json::{Value, json};

use super::super::test_project::{
    DRY, JSON, TEXT, folder, meta_now, nowhere, printed, printed_json,
};
use super::{ComponentCommand, run};

/// `atm component add`'s or `edit`'s options.
#[derive(Default)]
struct Options {
    label: Option<&'static str>,
    paths: Vec<&'static str>,
    review: Option<&'static str>,
    from_label: Option<&'static str>,
    assign: bool,
}

impl Options {
    fn add(self, id: &str) -> ComponentCommand {
        ComponentCommand::Add {
            component_id: id.into(),
            label: self.label.map(String::from),
            path: self.paths.into_iter().map(String::from).collect(),
            review: self.review.map(String::from),
            from_label: self.from_label.map(String::from),
            assign: self.assign,
        }
    }

    fn edit(self, id: &str) -> ComponentCommand {
        ComponentCommand::Edit {
            component_id: id.into(),
            label: self.label.map(String::from),
            add_path: self.paths.into_iter().map(String::from).collect(),
            review: self.review.map(String::from),
            from_label: self.from_label.map(String::from),
            assign: self.assign,
        }
    }
}

fn tasks() -> Value {
    json!([
        {"id": "T-1", "labels": ["ui"], "files": ["dashboard/a.ts"]},
        {"id": "T-2", "labels": ["ui"]},
        {"id": "T-3", "files": ["dashboard/b.ts"]}
    ])
}

#[test]
fn the_list_says_how_to_add_one_or_shows_each_with_its_details_and_count() {
    let mut empty = folder(json!([]), json!([]), json!({}));
    run(ComponentCommand::List, TEXT, &mut empty).unwrap();
    assert_eq!(
        printed(),
        "No components yet: atm component add <id> --path GLOB.\n"
    );
    let mut listed = folder(
        json!([{"id": "T-1", "components": ["ui"]}, {"id": "T-2", "components": ["ui", "cli"]}]),
        json!([]),
        json!({"components": [
            {"id": "ui", "label": "Dashboard", "paths": ["dashboard/**", "app/**"], "review": "async"},
            {"id": "cli", "paths": []},
            {"id": "docs", "label": "", "paths": []}
        ]}),
    );
    run(ComponentCommand::List, TEXT, &mut listed).unwrap();
    assert_eq!(
        printed(),
        "ui · “Dashboard” · dashboard/**, app/** · review async: 2 tasks\n\
         cli · no paths: 1 task\n\
         docs · no paths: 0 tasks\n"
    );
    run(ComponentCommand::List, JSON, &mut listed).unwrap();
    assert_eq!(
        printed_json()[1],
        json!({"id": "cli", "paths": [], "tasks": 1})
    );
}

#[test]
fn adding_says_what_its_label_and_globs_moved() {
    let mut f = folder(tasks(), json!([]), json!({}));
    run(Options::default().add("bare"), TEXT, &mut f).unwrap();
    assert_eq!(printed(), "Added the component bare.\n");
    let from_label = Options {
        from_label: Some("ui"),
        ..Options::default()
    };
    run(from_label.add("ui"), TEXT, &mut f).unwrap();
    assert_eq!(
        printed(),
        "Added the component ui: 2 tasks from the label ui.\n"
    );
    let by_files = Options {
        paths: vec!["dashboard/**"],
        assign: true,
        ..Options::default()
    };
    run(by_files.add("web"), TEXT, &mut f).unwrap();
    assert_eq!(printed(), "Added the component web: 2 by their files.\n");
    assert_eq!(
        meta_now(&mut f)["components"][2],
        json!({"id": "web", "paths": ["dashboard/**"]})
    );
}

#[test]
fn a_label_and_globs_together_say_the_label_s_tasks_then_the_more_by_their_files() {
    let mut f = folder(tasks(), json!([]), json!({}));
    let both = Options {
        from_label: Some("ui"),
        paths: vec!["dashboard/**"],
        assign: true,
        ..Options::default()
    };
    run(both.add("ui"), TEXT, &mut f).unwrap();
    assert_eq!(
        printed(),
        "Added the component ui: 2 tasks from the label ui, 1 more by their files.\n"
    );
}

#[test]
fn adding_with_json_prints_the_component_and_the_tasks_moved() {
    let mut f = folder(tasks(), json!([]), json!({}));
    let from_label = Options {
        from_label: Some("ui"),
        label: Some("Dashboard"),
        ..Options::default()
    };
    run(from_label.add("ui"), JSON, &mut f).unwrap();
    assert_eq!(
        printed_json(),
        json!({
            "component": {"id": "ui", "label": "Dashboard", "paths": []},
            "from_label": ["T-1", "T-2"],
            "by_files": []
        })
    );
}

#[test]
fn a_refused_add_prints_nothing_and_writes_nothing() {
    let mut f = folder(tasks(), json!([]), json!({}));
    let unknown_review = Options {
        review: Some("later"),
        ..Options::default()
    };
    assert!(run(unknown_review.add("ui"), TEXT, &mut f).is_err());
    assert_eq!(printed(), "");
    assert_eq!(meta_now(&mut f).get("components"), None);
}

/// A component named by what can't be an ID is none of the project's, said with those there are; one added again is
/// refused
#[test]
fn a_component_that_cant_be_one_is_said_with_those_there_are() {
    let mut none = folder(tasks(), json!([]), json!({}));
    assert_eq!(
        run(Options::default().edit("no such"), TEXT, &mut none)
            .unwrap_err()
            .to_string(),
        "no component 'no such'; the components: none yet"
    );
    let mut f = folder(
        tasks(),
        json!([]),
        json!({"components": [{"id": "ui", "paths": []}, {"id": "api", "paths": []}]}),
    );
    assert_eq!(
        run(Options::default().edit("no such"), TEXT, &mut f)
            .unwrap_err()
            .to_string(),
        "no component 'no such'; the components: ui, api"
    );
    assert!(run(Options::default().add("ui"), TEXT, &mut f).is_err());
    assert_eq!(printed(), "");
}

#[test]
fn an_edit_says_what_changed_what_moved_or_that_nothing_did() {
    let mut f = folder(
        tasks(),
        json!([]),
        json!({"components": [{"id": "ui", "paths": []}]}),
    );
    run(Options::default().edit("ui"), TEXT, &mut f).unwrap();
    assert_eq!(printed(), "ui: nothing changed\n");
    let changed = Options {
        label: Some("Dashboard"),
        review: Some("async"),
        ..Options::default()
    };
    run(changed.edit("ui"), TEXT, &mut f).unwrap();
    assert_eq!(printed(), "ui: changed label, review\n");
    let moved = Options {
        from_label: Some("ui"),
        paths: vec!["dashboard/**"],
        assign: true,
        ..Options::default()
    };
    run(moved.edit("ui"), TEXT, &mut f).unwrap();
    assert_eq!(
        printed(),
        "ui: changed paths, 2 tasks from the label ui, 1 more by their files\n"
    );
}

#[test]
fn an_edit_with_json_prints_the_component_what_changed_and_what_moved() {
    let mut f = folder(
        tasks(),
        json!([]),
        json!({"components": [{"id": "ui", "paths": []}]}),
    );
    let labeled = Options {
        label: Some("Dashboard"),
        ..Options::default()
    };
    run(labeled.edit("ui"), JSON, &mut f).unwrap();
    assert_eq!(
        printed_json(),
        json!({
            "component": {"id": "ui", "label": "Dashboard", "paths": []},
            "changed": ["label"],
            "from_label": [],
            "by_files": []
        })
    );
}

#[test]
fn a_rename_says_how_many_tasks_follow_it() {
    let rename = |from: &str, to: &str| ComponentCommand::Rename {
        component_id: from.into(),
        new: to.into(),
    };
    let mut f = folder(
        json!([{"id": "T-1", "components": ["ui"]}]),
        json!([{"id": "T-0", "components": ["ui"]}]),
        json!({"components": [{"id": "ui", "paths": []}, {"id": "cli", "paths": []}]}),
    );
    run(rename("ui", "web"), TEXT, &mut f).unwrap();
    assert_eq!(
        printed(),
        "Renamed the component ui to web: 2 tasks (1 archived) follow it.\n"
    );
    run(rename("cli", "tool"), TEXT, &mut f).unwrap();
    assert_eq!(
        printed(),
        "Renamed the component cli to tool: 0 tasks follow it.\n"
    );
    run(rename("web", "front"), JSON, &mut f).unwrap();
    assert_eq!(
        printed_json(),
        json!({"from": "web", "to": "front", "tasks": 1, "archived": 1})
    );
}

#[test]
fn a_dry_run_says_each_option_given_and_opens_no_project() {
    let all = Options {
        label: Some("Dashboard"),
        paths: vec!["a/**", "b/**"],
        review: Some("async"),
        from_label: Some("ui"),
        assign: true,
    };
    run(all.add("ui"), DRY, &mut nowhere()).unwrap();
    assert_eq!(
        printed(),
        "[dry-run] would add component ui --label Dashboard --path a/** --path b/** --review async --from-label ui --assign\n"
    );
    // An empty value is an option not given on add, and a removal on edit
    let empty = || Options {
        label: Some(""),
        review: Some(""),
        from_label: Some(""),
        ..Options::default()
    };
    run(empty().add("ui"), DRY, &mut nowhere()).unwrap();
    assert_eq!(printed(), "[dry-run] would add component ui\n");
    run(empty().edit("ui"), DRY, &mut nowhere()).unwrap();
    assert_eq!(
        printed(),
        "[dry-run] would edit component ui --label  --review \n"
    );
    let rename = ComponentCommand::Rename {
        component_id: "ui".into(),
        new: "web".into(),
    };
    run(rename, DRY, &mut nowhere()).unwrap();
    assert_eq!(printed(), "[dry-run] would rename component ui to web\n");
}

#[test]
fn a_command_in_a_folder_without_a_project_says_so() {
    assert!(run(ComponentCommand::List, TEXT, &mut nowhere()).is_err());
}
