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

fn ids(workspace: &str, project: &str) -> (WorkspaceId, ProjectId) {
    (
        WorkspaceId::parse(workspace).unwrap(),
        ProjectId::parse(project).unwrap(),
    )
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
    assert!(customization.project_views.is_empty());
}

#[test]
fn a_saved_customization_reads_back_as_it_was_set() {
    let (workspace, project) = ids("default", "atm");
    let mut chosen = Customization {
        project_view: tabs(&[("reviews", true), ("kanban", true)]),
        timeline_strip: true,
        ..Customization::default()
    };
    chosen
        .project_views
        .entry(workspace.clone())
        .or_default()
        .insert(project.clone(), tabs(&[("inbox", true)]));
    let mut kept = CustomizationRecord::default();
    kept.set(&chosen).unwrap();
    let text = serde_json::to_string(&kept).unwrap();
    let read: CustomizationRecord = serde_json::from_str(&text).unwrap();
    let customization = read.customization();

    assert_eq!(shown(&customization.project_view), ["reviews", "kanban"]);
    // The tabs it lacked follow, hidden, in their default order
    assert_eq!(
        order(&customization.project_view)[..4],
        ["reviews", "kanban", "list", "graph"]
    );
    assert!(customization.timeline_strip);
    assert_eq!(
        shown(customization.view_of_project(&workspace, &project)),
        ["inbox"]
    );
}

#[test]
fn a_project_without_its_own_view_uses_the_default_one() {
    let (workspace, project) = ids("default", "atm");
    let (_, other) = ids("default", "cmd");
    let mut customization = Customization::default();
    customization
        .project_views
        .entry(workspace.clone())
        .or_default()
        .insert(project, tabs(&[("list", true)]));

    assert_eq!(
        customization.view_of_project(&workspace, &other),
        customization.project_view.as_slice()
    );
    let elsewhere = WorkspaceId::parse("work").unwrap();
    assert_eq!(
        shown(customization.view_of_project(&elsewhere, &other)),
        ["kanban"]
    );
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
        "project_views": {"default": {"atm": [{"tab": "list", "shown": false}], "cmd": [{"tab": "inbox", "shown": true}]}}
    }))
    .customization();

    assert_eq!(
        customization.project_view,
        Customization::default().project_view
    );
    // atm's own view showed nothing: it uses the default one again; cmd keeps its own
    let (workspace, atm) = ids("default", "atm");
    let (_, cmd) = ids("default", "cmd");
    assert_eq!(
        shown(customization.view_of_project(&workspace, &atm)),
        ["kanban"]
    );
    assert_eq!(
        shown(customization.view_of_project(&workspace, &cmd)),
        ["inbox"]
    );
}

#[test]
fn a_workspace_whose_projects_views_all_show_nothing_is_left_out() {
    let customization = record(json!({
        "project_views": {"default": {"atm": [{"tab": "list", "shown": false}]}}
    }))
    .customization();
    assert!(customization.project_views.is_empty());
}

#[test]
fn a_part_of_the_wrong_type_reads_as_not_set() {
    let customization = record(json!({
        "project_view": "kanban",
        "all_projects_view": [{"tab": "board"}, 5, {"tab": "list", "shown": true}],
        "timeline_strip": "yes",
        "project_views": {"default": 3}
    }))
    .customization();

    assert_eq!(
        customization.project_view,
        Customization::default().project_view
    );
    assert_eq!(shown(&customization.all_projects_view), ["list"]);
    assert!(!customization.timeline_strip);
    assert!(customization.project_views.is_empty());
}

#[test]
fn what_a_newer_atm_kept_stays_when_this_one_sets_its_own() {
    let mut kept = record(json!({
        "chips": [{"chip": "priority", "as": "text"}],
        "project_view": [{"tab": "kanban", "shown": true}],
        "timeline_strip": "on"
    }));
    let chosen = Customization {
        timeline_strip: true,
        ..Customization::default()
    };
    kept.set(&chosen).unwrap();
    let written = serde_json::to_value(&kept).unwrap();

    assert_eq!(
        written["chips"],
        json!([{"chip": "priority", "as": "text"}])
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
    let (workspace, project) = ids("default", "atm");
    let cases: Vec<(&str, Box<Change>, &str)> = vec![
        (
            "an unknown tab",
            Box::new(|c| c.project_view.push(ViewTab::of("roadmap", true))),
            "\"roadmap\" isn't a tab of the default project view",
        ),
        (
            "a project tab in All Projects",
            Box::new(|c| c.all_projects_view.push(ViewTab::of("inbox", false))),
            "\"inbox\" isn't a tab of the All Projects view",
        ),
        (
            "a tab twice",
            Box::new(|c| c.project_view.push(ViewTab::of("kanban", false))),
            "the default project view has \"kanban\" twice",
        ),
        (
            "none shown",
            Box::new(|c| c.all_projects_view.iter_mut().for_each(|t| t.shown = false)),
            "the All Projects view shows no tab",
        ),
        (
            "a project's own view showing none",
            Box::new(move |c| {
                c.project_views
                    .entry(workspace.clone())
                    .or_default()
                    .insert(project.clone(), tabs(&[("kanban", false)]));
            }),
            "the view of atm in default shows no tab",
        ),
    ];
    for (case, change, message) in cases {
        let mut chosen = Customization::default();
        change(&mut chosen);
        let mut kept = CustomizationRecord::default();
        let refused = kept.set(&chosen).expect_err(case);
        assert!(
            matches!(&refused, Error::Invalid(m) if m.starts_with(message)),
            "{case}: {refused}"
        );
        assert_eq!(kept, CustomizationRecord::default(), "{case}");
    }
}

#[test]
fn a_customization_with_a_field_it_doesnt_have_or_an_id_that_isnt_one_isnt_one() {
    let mut value = serde_json::to_value(Customization::default()).unwrap();
    value["pills"] = json!("advanced");
    assert!(serde_json::from_value::<Customization>(value).is_err());

    let mut value = serde_json::to_value(Customization::default()).unwrap();
    value["project_views"] = json!({"../x": {}});
    assert!(serde_json::from_value::<Customization>(value).is_err());

    // project_views may be left out
    let mut value = serde_json::to_value(Customization::default()).unwrap();
    value.as_object_mut().unwrap().remove("project_views");
    assert_eq!(
        serde_json::from_value::<Customization>(value).unwrap(),
        Customization::default()
    );
}
