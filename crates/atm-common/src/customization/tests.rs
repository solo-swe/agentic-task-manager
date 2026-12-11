use serde_json::json;

use super::*;

fn record(value: serde_json::Value) -> CustomizationRecord {
    serde_json::from_value(value).expect("a record")
}

fn shown(view: &[ViewTab]) -> Vec<&str> {
    view.iter()
        .filter(|t| t.shown)
        .map(|t| t.tab.as_str())
        .collect()
}

fn order(view: &[ViewTab]) -> Vec<&str> {
    view.iter().map(|t| t.tab.as_str()).collect()
}

fn tabs(entries: &[(&str, bool)]) -> Vec<ViewTab> {
    entries
        .iter()
        .map(|(tab, shown)| ViewTab::of(tab, *shown))
        .collect()
}

#[test]
fn a_new_user_sees_kanban_and_all_projects_overview_without_the_strip() {
    let customization = CustomizationRecord::default().customization();
    assert_eq!(customization, Customization::default());
    assert_eq!(shown(&customization.project_view), ["kanban"]);
    assert_eq!(order(&customization.project_view), PROJECT_TABS);
    assert_eq!(shown(&customization.all_projects_view), ["projects"]);
    assert_eq!(order(&customization.all_projects_view), ALL_PROJECTS_TABS);
    assert!(!customization.timeline_strip);
}

#[test]
fn a_saved_customization_reads_back_as_it_was_set() {
    let chosen = Customization {
        project_view: tabs(&[("reviews", true), ("kanban", true)]),
        all_projects_view: tabs(&[("board", true), ("projects", false)]),
        timeline_strip: true,
    };
    let mut record = CustomizationRecord::default();
    record.set(&chosen).unwrap();
    let text = serde_json::to_string(&record).unwrap();
    let customization = serde_json::from_str::<CustomizationRecord>(&text)
        .unwrap()
        .customization();

    assert_eq!(shown(&customization.project_view), ["reviews", "kanban"]);
    // The tabs it lacked follow, hidden, in their default order
    assert_eq!(
        order(&customization.project_view)[..4],
        ["reviews", "kanban", "list", "graph"]
    );
    assert_eq!(shown(&customization.all_projects_view), ["board"]);
    assert!(customization.timeline_strip);
}

#[test]
fn a_tab_this_atm_doesnt_know_is_left_out_and_one_it_lacks_added_hidden() {
    // A newer atm's tab, an older one's that is gone, one twice
    let customization = record(json!({
        "project_view": [
            {"tab": "roadmap", "shown": true},
            {"tab": "list", "shown": true},
            {"tab": "list", "shown": false},
            {"tab": "kanban", "shown": false}
        ],
        "all_projects_view": [{"tab": "board", "shown": true}, {"tab": "analysis", "shown": true}]
    }))
    .customization();

    assert_eq!(shown(&customization.project_view), ["list"]);
    assert_eq!(
        order(&customization.project_view)[..3],
        ["list", "kanban", "graph"]
    );
    assert_eq!(customization.project_view.len(), PROJECT_TABS.len());
    assert_eq!(shown(&customization.all_projects_view), ["board"]);
    assert_eq!(
        customization.all_projects_view.len(),
        ALL_PROJECTS_TABS.len()
    );
}

#[test]
fn a_view_showing_none_of_this_atms_tabs_is_its_default() {
    let customization = record(json!({
        "project_view": [{"tab": "roadmap", "shown": true}, {"tab": "kanban", "shown": false}],
        "all_projects_view": [{"tab": "board", "shown": false}]
    }))
    .customization();

    assert_eq!(customization, Customization::default());
}

#[test]
fn a_part_of_the_wrong_type_reads_as_not_set() {
    let customization = record(json!({
        "project_view": "kanban",
        "all_projects_view": [{"tab": "board"}, 5, {"tab": "list", "shown": true}],
        "timeline_strip": "yes"
    }))
    .customization();

    assert_eq!(
        customization.project_view,
        Customization::default().project_view
    );
    assert_eq!(shown(&customization.all_projects_view), ["list"]);
    assert!(!customization.timeline_strip);
}

#[test]
fn what_a_newer_atm_kept_stays_when_this_one_sets_its_own() {
    // A newer atm's chips, and the per-project views an earlier build of this one wrote
    let mut record = record(json!({
        "chips": [{"chip": "priority", "as": "text"}],
        "project_views": {"default": {"atm": [{"tab": "inbox", "shown": true}]}},
        "project_view": [{"tab": "kanban", "shown": true}],
        "timeline_strip": "on"
    }));
    let chosen = Customization {
        timeline_strip: true,
        ..Customization::default()
    };
    record.set(&chosen).unwrap();
    let written = serde_json::to_value(&record).unwrap();

    assert_eq!(
        written["chips"],
        json!([{"chip": "priority", "as": "text"}])
    );
    assert_eq!(
        written["project_views"],
        json!({"default": {"atm": [{"tab": "inbox", "shown": true}]}})
    );
    // The one of the wrong type is replaced by what was set
    assert_eq!(written["timeline_strip"], json!(true));
    assert_eq!(
        written["project_view"][0],
        json!({"tab": "kanban", "shown": true})
    );
}

/// A case's change to a customization
type Change = dyn Fn(&mut Customization);

#[test]
fn a_view_that_cant_be_kept_is_refused_and_nothing_changes() {
    let cases: Vec<(&str, Box<Change>, &str)> = vec![
        (
            "an unknown tab",
            Box::new(|c| c.project_view.push(ViewTab::of("roadmap", true))),
            "\"roadmap\" isn't a tab of the project view",
        ),
        (
            "a project tab in All Projects",
            Box::new(|c| c.all_projects_view.push(ViewTab::of("inbox", false))),
            "\"inbox\" isn't a tab of the All Projects view",
        ),
        (
            "a tab twice",
            Box::new(|c| c.project_view.push(ViewTab::of("kanban", false))),
            "the project view has \"kanban\" twice",
        ),
        (
            "none shown",
            Box::new(|c| c.all_projects_view.iter_mut().for_each(|t| t.shown = false)),
            "the All Projects view shows no tab",
        ),
    ];
    for (case, change, message) in cases {
        let mut chosen = Customization::default();
        change(&mut chosen);
        let mut record = CustomizationRecord::default();
        let refusal = record.set(&chosen).expect_err(case);
        assert!(
            matches!(&refusal, Error::Invalid(m) if m.starts_with(message)),
            "{case}: {refusal}"
        );
        assert_eq!(record, CustomizationRecord::default(), "{case}");
    }
}

#[test]
fn a_customization_with_a_field_it_doesnt_have_isnt_one() {
    for field in ["pills", "project_views"] {
        let mut value = serde_json::to_value(Customization::default()).unwrap();
        value[field] = json!({});
        assert!(
            serde_json::from_value::<Customization>(value).is_err(),
            "{field}"
        );
    }
}
