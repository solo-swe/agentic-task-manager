//! The customization's commands, called as the page calls them from a mock app whose state is an atm of memory parts:
//! what each answers, the revision a change names, and each refusal as atm-lib's kind, nothing kept. What a view may be
//! is atm-common's, how it is kept atm-db's.

use atm_lib::runtime::MemoryRuntime;
use serde_json::{Value, json};
use tauri::Manager;
use tauri::async_runtime::block_on;

use super::super::tests::app_on;
use super::*;

/// The defaults, the Task List shown as well.
fn with_list() -> Value {
    let mut customization = Customization::default();
    customization.project_view[1].shown = true;
    serde_json::to_value(customization).unwrap()
}

#[test]
fn the_page_reads_the_defaults_then_a_change_from_what_it_read_is_kept() {
    let atm = MemoryRuntime::default();
    let app = app_on(&atm);
    let read = json!(block_on(customization(app.state())).unwrap());
    assert_eq!(read["customization"], json!(Customization::default()));
    assert_eq!(read["kept"], json!(false));
    let revision = read["revision"].as_str().unwrap().to_string();

    let kept = json!(
        block_on(customize(
            app.state(),
            RequestBody::from_json(with_list()),
            Some(revision.clone()),
        ))
        .unwrap()
    );
    assert_eq!(kept["customization"], with_list());
    assert_ne!(kept["revision"], json!(revision));
    assert_eq!(json!(block_on(customization(app.state())).unwrap()), kept);
}

#[test]
fn a_change_from_a_revision_another_window_changed_is_a_conflict() {
    let atm = MemoryRuntime::default();
    let app = app_on(&atm);
    let revision = json!(block_on(customization(app.state())).unwrap())["revision"]
        .as_str()
        .unwrap()
        .to_string();
    block_on(customize(
        app.state(),
        RequestBody::from_json(with_list()),
        None,
    ))
    .unwrap();

    let refused = block_on(customize(
        app.state(),
        RequestBody::from_json(json!(Customization::default())),
        Some(revision),
    ))
    .unwrap_err();
    assert!(matches!(refused, AppError::Conflict(_)), "{refused:?}");
    assert_eq!(
        json!(block_on(customization(app.state())).unwrap())["customization"],
        with_list()
    );
}

#[test]
fn a_body_that_isnt_a_customization_is_invalid_and_nothing_is_kept() {
    let mut none_shown = with_list();
    none_shown["project_view"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .for_each(|tab| tab["shown"] = json!(false));
    for (case, body) in [
        ("a list", json!([with_list()])),
        ("a view missing", json!({"project_view": []})),
        ("none shown", none_shown),
    ] {
        let atm = MemoryRuntime::default();
        let app = app_on(&atm);
        let refused =
            block_on(customize(app.state(), RequestBody::from_json(body), None)).unwrap_err();
        assert!(
            matches!(refused, AppError::Invalid(_)),
            "{case}: {refused:?}"
        );
        assert_eq!(atm.customization().text(), "", "{case}");
    }
}
