use serde_json::json;

use super::*;

fn record(text: &str) -> CustomizationRecord {
    CustomizationRecord::of_text(text)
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

fn chips(chips: &[CardChip]) -> Vec<(&str, bool, ChipLook)> {
    chips
        .iter()
        .map(|c| (c.chip.as_str(), c.shown, c.look))
        .collect()
}

fn chip(chip: &str, shown: bool, look: ChipLook) -> CardChip {
    CardChip {
        chip: chip.to_string(),
        shown,
        look,
    }
}

fn on(features: &[FeatureSwitch]) -> Vec<&str> {
    features
        .iter()
        .filter(|f| f.on)
        .map(|f| f.feature.as_str())
        .collect()
}

fn switch(feature: &str, on: bool) -> FeatureSwitch {
    FeatureSwitch {
        feature: feature.to_string(),
        on,
    }
}

fn key(action: &str, platform: PlatformFamily, combo: Option<&str>) -> ShortcutChoice {
    ShortcutChoice {
        action: ShortcutAction::parse(action).unwrap(),
        platform,
        key: combo.map(|c| KeyCombo::parse(c).unwrap()),
    }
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
    assert_eq!(
        chips(&customization.card_chips),
        [
            ("priority", true, ChipLook::Text),
            ("kind", false, ChipLook::Text),
            ("labels", false, ChipLook::Text),
            ("components", false, ChipLook::Text),
        ]
    );
    assert_eq!(customization.pills, PillStyle::Basic);
    let order: Vec<&str> = customization
        .features
        .iter()
        .map(|f| f.feature.as_str())
        .collect();
    assert_eq!(order, FEATURES);
    assert_eq!(on(&customization.features), ["project_switcher"]);
}

fn all_but_the_zoom_shell() -> Vec<&'static str> {
    FEATURES
        .iter()
        .copied()
        .filter(|f| *f != "zoom_shell")
        .collect()
}

#[test]
fn features_not_kept_are_off_for_a_new_user_and_on_for_one_who_kept_a_customization_before() {
    let new = CustomizationRecord::default().customization();
    assert_eq!(on(&new.features), ["project_switcher"]);
    let before = record("project_view.0 = kanban\nproject_view.0.shown = true\n").customization();
    assert_eq!(on(&before.features), all_but_the_zoom_shell());
    let mut kept = CustomizationRecord::default();
    kept.set(&Customization::default()).unwrap();
    assert_eq!(on(&kept.customization().features), ["project_switcher"]);
}

#[test]
fn the_features_are_read_by_name_each_as_its_first_entry_says_the_rest_off() {
    let customization = record(
        "features.live_reviews = true\nfeatures.roadmap = true\nfeatures.dependencies = true\n\
         features.inbox = true\nfeatures.progress = yes\nfeatures.activity.on = true\n",
    )
    .customization();
    assert_eq!(
        on(&customization.features),
        ["reviews", "live_reviews", "inbox", "project_switcher"]
    );
    assert_eq!(customization.features.len(), FEATURES.len());
    let customization = record("features = inbox\n").customization();
    assert_eq!(on(&customization.features), all_but_the_zoom_shell());
}

#[test]
fn the_project_switcher_is_on_for_every_user_until_turned_off_and_kept_off() {
    let switcher = |c: &Customization| on(&c.features).contains(&"project_switcher");
    assert!(switcher(&CustomizationRecord::default().customization()));
    assert!(switcher(&record("features.inbox = true\n").customization()));
    assert!(switcher(
        &record("project_view.0 = kanban\nproject_view.0.shown = true\n").customization()
    ));
    let mut kept = CustomizationRecord::default();
    kept.set(&Customization {
        features: vec![
            switch("zoom_shell", true),
            switch("project_switcher", false),
        ],
        ..Customization::default()
    })
    .unwrap();
    assert_eq!(on(&kept.customization().features), ["zoom_shell"]);
    assert!(
        kept.to_text()
            .contains("features.project_switcher = false\n")
    );
}

#[test]
fn the_zoom_shell_is_off_for_every_user_until_turned_on_and_kept_on() {
    let off = |c: &Customization| !on(&c.features).contains(&"zoom_shell");
    assert!(off(&CustomizationRecord::default().customization()));
    assert!(off(&record(
        "project_view.0 = kanban\nproject_view.0.shown = true\n"
    )
    .customization()));
    assert!(off(&record("features.inbox = true\n").customization()));
    let mut kept = CustomizationRecord::default();
    kept.set(&Customization {
        features: vec![switch("zoom_shell", true)],
        ..Customization::default()
    })
    .unwrap();
    assert_eq!(on(&kept.customization().features), ["zoom_shell"]);
    assert!(kept.to_text().contains("features.zoom_shell = true\n"));
}

#[test]
fn a_record_keeps_any_once_set_or_with_a_field_of_a_newer_atm_none_empty() {
    assert!(!CustomizationRecord::default().keeps_any());
    let mut set = CustomizationRecord::default();
    set.set(&Customization::default()).unwrap();
    assert!(set.keeps_any());
    assert!(record("layout = compact\n").keeps_any());
    let wrong = record("pills = 3\n");
    assert!(wrong.keeps_any());
    assert_eq!(wrong.to_text(), "pills = 3\n");
}

#[test]
fn a_saved_customization_reads_back_as_it_was_set() {
    let chosen = Customization {
        project_view: tabs(&[("reviews", true), ("kanban", true)]),
        all_projects_view: tabs(&[("board", true), ("projects", false)]),
        timeline_strip: true,
        card_chips: vec![
            chip("labels", true, ChipLook::Color),
            chip("priority", false, ChipLook::Text),
            chip("kind", true, ChipLook::Text),
        ],
        pills: PillStyle::Hidden,
        features: vec![switch("inbox", true), switch("analysis", false)],
        new_project_review: ReviewMode::Blocker,
        keys: vec![
            key("close_tab", PlatformFamily::Mac, Some("CmdOrCtrl+E")),
            key("reload", PlatformFamily::Others, None),
        ],
    };
    let mut record = CustomizationRecord::default();
    record.set(&chosen).unwrap();
    let text = record.to_text();
    for line in [
        "keys.0 = close_tab",
        "keys.0.platform = mac",
        "keys.0.key = CmdOrCtrl+E",
        "keys.1 = reload",
        "keys.1.platform = others",
        "card_chips.0 = labels",
        "card_chips.0.look = color",
        "card_chips.0.shown = true",
        "features.inbox = true",
        "new_project_review = blocker",
        "pills = hidden",
        "project_view.0 = reviews",
        "project_view.0.shown = true",
    ] {
        assert!(text.lines().any(|l| l == line), "{line} in {text}");
    }
    let customization = CustomizationRecord::of_text(&text).customization();

    assert_eq!(shown(&customization.project_view), ["reviews", "kanban"]);
    assert_eq!(
        order(&customization.project_view)[..4],
        ["reviews", "kanban", "list", "graph"]
    );
    assert_eq!(shown(&customization.all_projects_view), ["board"]);
    assert!(customization.timeline_strip);
    assert_eq!(
        chips(&customization.card_chips),
        [
            ("labels", true, ChipLook::Color),
            ("priority", false, ChipLook::Text),
            ("kind", true, ChipLook::Text),
            ("components", false, ChipLook::Text),
        ]
    );
    assert_eq!(on(&customization.features), ["inbox"]);
    assert_eq!(customization.features.len(), FEATURES.len());
    assert_eq!(customization.new_project_review, ReviewMode::Blocker);
    assert_eq!(customization.keys, chosen.keys);
    assert!(!text.contains("keys.1.key"), "{text}");
}

#[test]
fn keys_are_read_leniently_a_bad_entry_left_out_and_the_rest_kept() {
    let customization = record(
        "keys.0 = close_tab\nkeys.0.platform = mac\nkeys.0.key = CmdOrCtrl+E\n\
         keys.1 = reload\nkeys.1.platform = others\n\
         keys.2 = new_window\nkeys.2.platform = mac\nkeys.2.key = not a key\n\
         keys.3 = find\nkeys.3.platform = windows\nkeys.3.key = CmdOrCtrl+G\n\
         keys.4 = quit\nkeys.4.platform = mac\nkeys.4.key = CmdOrCtrl+Q\n\
         keys.5 = close_tab\nkeys.5.platform = mac\nkeys.5.key = CmdOrCtrl+X\n\
         keys.6 = project_tabs\nkeys.6.platform = mac\nkeys.6.key = Alt+CmdOrCtrl+Digit1\n\
         keys.7 = Bad-Name\nkeys.7.platform = mac\nkeys.7.key = CmdOrCtrl+Y\n",
    )
    .customization();
    assert_eq!(
        customization.keys,
        [
            key("close_tab", PlatformFamily::Mac, Some("CmdOrCtrl+E")),
            key("reload", PlatformFamily::Others, None),
        ]
    );
    assert_eq!(record("").customization().keys, []);
    assert_eq!(record("keys = 3\n").customization().keys, []);
}

#[test]
fn keys_that_cant_be_kept_are_refused_and_nothing_changes() {
    let mut record = CustomizationRecord::default();
    let mut chosen = Customization {
        keys: vec![
            key("close_tab", PlatformFamily::Mac, Some("CmdOrCtrl+E")),
            key("close_tab", PlatformFamily::Mac, None),
        ],
        ..Customization::default()
    };
    assert!(record.set(&chosen).is_err());
    assert_eq!(record, CustomizationRecord::default());
    chosen.keys = vec![key("quit", PlatformFamily::Mac, None)];
    assert!(record.set(&chosen).is_err());
}

#[test]
fn a_page_from_before_keys_sends_none_and_is_still_a_customization() {
    let mut sent: serde_json::Value = serde_json::to_value(Customization::default()).unwrap();
    sent.as_object_mut().unwrap().remove("keys");
    let read: Customization = serde_json::from_value(sent).unwrap();
    assert_eq!(read.keys, []);
}

#[test]
fn reviews_is_off_for_a_new_user_and_on_for_one_whose_features_were_kept_before_it_had_a_switch() {
    let new = CustomizationRecord::default().customization();
    assert!(!on(&new.features).contains(&"reviews"));
    let before = record("features.inbox = true\n").customization();
    assert_eq!(
        on(&before.features),
        ["reviews", "inbox", "project_switcher"]
    );
    let off = record("features.reviews = false\n").customization();
    assert_eq!(on(&off.features), ["project_switcher"]);
}

#[test]
fn a_new_project_starts_with_the_chosen_review_mode_only_while_reviews_is_on() {
    let with = |reviews: bool, mode: ReviewMode| Customization {
        features: vec![switch("reviews", reviews)],
        new_project_review: mode,
        ..Customization::default()
    };
    for mode in ReviewMode::ALL.iter().copied() {
        assert_eq!(with(true, mode).new_project_review(), mode, "{mode}");
        assert_eq!(
            with(false, mode).new_project_review(),
            ReviewMode::None,
            "{mode}"
        );
    }
    assert_eq!(
        CustomizationRecord::default()
            .customization()
            .new_project_review(),
        ReviewMode::None
    );
    let before = record("features.inbox = true\n").customization();
    assert_eq!(before.new_project_review(), ReviewMode::Async);
}

#[test]
fn the_new_projects_review_mode_is_read_by_name_anything_else_or_none_sent_is_async_as_before() {
    for (kept, expected) in [
        ("none", ReviewMode::None),
        ("batch", ReviewMode::Batch),
        ("weekly", ReviewMode::Async),
        ("2", ReviewMode::Async),
    ] {
        let customization = record(&format!("new_project_review = {kept}\n")).customization();
        assert_eq!(customization.new_project_review, expected, "{kept}");
    }
    let mut page = serde_json::to_value(Customization::default()).unwrap();
    assert_eq!(page["new_project_review"], json!("async"));
    page.as_object_mut().unwrap().remove("new_project_review");
    let sent: Customization = serde_json::from_value(page).unwrap();
    assert_eq!(sent.new_project_review, ReviewMode::Async);
}

#[test]
fn the_pills_are_read_by_name_a_name_this_atm_doesnt_have_basic() {
    for (kept, expected) in [
        ("hidden", PillStyle::Hidden),
        ("basic", PillStyle::Basic),
        ("advanced", PillStyle::Advanced),
        ("floating", PillStyle::Basic),
        ("true", PillStyle::Basic),
    ] {
        let customization = record(&format!("pills = {kept}\n")).customization();
        assert_eq!(customization.pills, expected, "{kept}");
    }
    let written = serde_json::to_value(Customization::default()).unwrap();
    assert_eq!(written["pills"], json!("basic"));
}

#[test]
fn the_cards_chips_are_read_as_the_views_are_and_may_show_none() {
    let cases = [
        (
            "none shown: cards show no chip",
            "card_chips.0 = kind\ncard_chips.0.shown = false\ncard_chips.0.look = color\n\
             card_chips.1 = priority\ncard_chips.1.shown = false\ncard_chips.1.look = text\n",
            vec![
                ("kind", false, ChipLook::Color),
                ("priority", false, ChipLook::Text),
                ("labels", false, ChipLook::Text),
                ("components", false, ChipLook::Text),
            ],
        ),
        (
            "a newer atm's chip left out, one twice kept once, a look it doesn't know or none left out",
            "card_chips.0 = estimate\ncard_chips.0.shown = true\ncard_chips.0.look = text\n\
             card_chips.1 = components\ncard_chips.1.shown = true\ncard_chips.1.look = color\n\
             card_chips.2 = components\ncard_chips.2.shown = false\ncard_chips.2.look = text\n\
             card_chips.3 = labels\ncard_chips.3.shown = true\ncard_chips.3.look = icon\n\
             card_chips.4 = kind\ncard_chips.4.shown = true\n\
             card_chips.5.shown = true\n",
            vec![
                ("components", true, ChipLook::Color),
                ("priority", false, ChipLook::Text),
                ("kind", false, ChipLook::Text),
                ("labels", false, ChipLook::Text),
            ],
        ),
    ];
    for (case, kept, expected) in cases {
        let customization = record(kept).customization();
        assert_eq!(chips(&customization.card_chips), expected, "{case}");
    }
    let customization = record("card_chips = priority\n").customization();
    assert_eq!(
        customization.card_chips,
        Customization::default().card_chips
    );
}

#[test]
fn a_tab_this_atm_doesnt_know_is_left_out_and_one_it_lacks_added_hidden() {
    let customization = record(
        "project_view.0 = roadmap\nproject_view.0.shown = true\n\
         project_view.1 = list\nproject_view.1.shown = true\n\
         project_view.2 = list\nproject_view.2.shown = false\n\
         project_view.3 = kanban\nproject_view.3.shown = false\n\
         all_projects_view.0 = board\nall_projects_view.0.shown = true\n\
         all_projects_view.1 = analysis\nall_projects_view.1.shown = true\n",
    )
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
    let customization = record(
        "project_view.0 = roadmap\nproject_view.0.shown = true\n\
         project_view.1 = kanban\nproject_view.1.shown = false\n\
         all_projects_view.0 = board\nall_projects_view.0.shown = false\n",
    )
    .customization();

    assert_eq!(
        customization.project_view,
        Customization::default().project_view
    );
    assert_eq!(
        customization.all_projects_view,
        Customization::default().all_projects_view
    );
}

#[test]
fn a_part_of_the_wrong_type_reads_as_not_set() {
    let customization = record(
        "project_view = kanban\n\
         all_projects_view.0 = board\nall_projects_view.1.shown = true\n\
         all_projects_view.2 = list\nall_projects_view.2.shown = true\n\
         timeline_strip = yes\n",
    )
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
    let mut record = record(
        "chips.0 = priority\nchips.0.as = text\n\
         project_views.default.atm.0 = inbox\n\
         project_view.0 = kanban\nproject_view.0.shown = true\n\
         timeline_strip = on\n",
    );
    let chosen = Customization {
        timeline_strip: true,
        ..Customization::default()
    };
    record.set(&chosen).unwrap();
    let written = record.to_text();

    for line in [
        "chips.0 = priority",
        "chips.0.as = text",
        "project_views.default.atm.0 = inbox",
        "timeline_strip = true",
        "project_view.0 = kanban",
        "project_view.0.shown = true",
    ] {
        assert!(written.lines().any(|l| l == line), "{line} in {written}");
    }
    assert!(!written.contains("timeline_strip = on"), "{written}");
}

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
        (
            "an unknown chip",
            Box::new(|c| c.card_chips.push(chip("estimate", true, ChipLook::Text))),
            "\"estimate\" isn't a chip task cards show",
        ),
        (
            "a chip twice",
            Box::new(|c| c.card_chips.push(chip("labels", true, ChipLook::Color))),
            "the cards' chips have \"labels\" twice",
        ),
        (
            "an unknown feature",
            Box::new(|c| c.features.push(switch("roadmap", true))),
            "\"roadmap\" isn't a feature",
        ),
        (
            "a feature twice",
            Box::new(|c| c.features.push(switch("inbox", true))),
            "the features have \"inbox\" twice",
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
fn a_json_file_is_read_to_be_moved() {
    let text = r#"{"project_view":[{"tab":"list","shown":true},5],"features":[{"feature":"inbox","on":true}],
                   "card_chips":[{"chip":"kind","shown":true,"look":"color"}],"pills":3,"timeline_strip":true}"#;
    let moved = CustomizationRecord::config_of_json(text).unwrap();
    assert_eq!(
        moved.to_text(),
        "card_chips.0 = kind\ncard_chips.0.look = color\ncard_chips.0.shown = true\nfeatures.inbox = true\n\
         project_view.0 = list\nproject_view.0.shown = true\ntimeline_strip = true\n"
    );
    assert_eq!(CustomizationRecord::config_of_json("not json"), None);
}

#[test]
fn a_chip_is_written_with_its_look_by_name() {
    let value = serde_json::to_value(chip("labels", true, ChipLook::Color)).unwrap();
    assert_eq!(
        value,
        json!({"chip": "labels", "shown": true, "look": "color"})
    );
    let mut value = serde_json::to_value(Customization::default()).unwrap();
    value["card_chips"][0]["look"] = json!("icon");
    assert!(
        serde_json::from_value::<Customization>(value).is_err(),
        "a look this atm doesn't have isn't one"
    );
}

#[test]
fn a_customization_with_a_field_it_doesnt_have_isnt_one() {
    for field in ["layout", "project_views"] {
        let mut value = serde_json::to_value(Customization::default()).unwrap();
        value[field] = json!({});
        assert!(
            serde_json::from_value::<Customization>(value).is_err(),
            "{field}"
        );
    }
}
