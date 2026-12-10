//! The project's logo: set from a path where atm runs, kept relative to the working copy (a test's own folder), found,
//! refused when it isn't an image in the project, and removed.

use std::path::Path;

use atm_db::MemoryStore;
use serde_json::{Map, json};

use super::super::test_support::{meta, project_with};
use super::{get_logo, relative_to, set_logo, unset_logo};
use crate::project::Project;
use crate::runtime::MemoryRuntime;
use atm_common::test_dir::TestDir;

/// A project whose working copy is `folder`
fn in_folder(folder: &Path) -> Project {
    let store = MemoryStore::new(Vec::new(), Vec::new(), &Map::new())
        .unwrap()
        .with_here(folder.to_str().unwrap(), "main");
    MemoryRuntime::of(store).open("p1")
}

const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"/>"#;

#[test]
fn a_logo_is_set_relative_to_the_working_copy_and_found_there() {
    let dir = TestDir::new();
    std::fs::create_dir_all(dir.path().join("assets")).unwrap();
    std::fs::write(dir.path().join("assets/logo.svg"), SVG).unwrap();
    let mut p = in_folder(dir.path());
    // From where atm runs: a folder in the project
    assert_eq!(
        set_logo(&mut p, "logo.svg", &dir.path().join("assets")).unwrap(),
        "assets/logo.svg"
    );
    assert_eq!(meta(&p)["logo"], "assets/logo.svg");
    let (found, set) = get_logo(&p).unwrap();
    assert_eq!(set.as_deref(), Some("assets/logo.svg"));
    let found = found.unwrap();
    assert_eq!(found.content_type, "image/svg+xml");
    assert!(found.file.ends_with("assets/logo.svg"));
}

#[test]
fn a_logo_that_isnt_an_image_in_the_project_is_refused_and_nothing_written() {
    let dir = TestDir::new();
    std::fs::write(dir.path().join("notes.txt"), "text").unwrap();
    let mut p = in_folder(dir.path());
    for path in ["notes.txt", "missing.svg", "../outside.svg"] {
        assert!(set_logo(&mut p, path, dir.path()).is_err(), "{path}");
    }
    assert_eq!(meta(&p).get("logo"), None);
}

#[test]
fn a_store_without_a_working_copy_keeps_the_path_as_given_and_finds_none() {
    let mut p = project_with(&json!([]), &json!([]), &json!({}));
    assert_eq!(
        set_logo(&mut p, "assets/logo.svg", Path::new("/anywhere")).unwrap(),
        "assets/logo.svg"
    );
    let (found, set) = get_logo(&p).unwrap();
    assert_eq!(
        (found.is_none(), set.as_deref()),
        (true, Some("assets/logo.svg"))
    );
}

#[test]
fn a_logo_is_removed_once() {
    let mut p = project_with(&json!([]), &json!([]), &json!({"logo": "a.svg"}));
    assert!(unset_logo(&mut p).unwrap());
    assert!(!unset_logo(&mut p).unwrap());
    assert_eq!(get_logo(&p).unwrap().1, None);
}

#[test]
fn a_logo_setting_that_isnt_a_path_names_none_and_is_removed_as_any_other() {
    let mut p = project_with(&json!([]), &json!([]), &json!({"logo": 3}));
    assert_eq!(get_logo(&p).unwrap(), (None, None));
    assert!(unset_logo(&mut p).unwrap(), "what the file had there goes");
    assert_eq!(meta(&p).get("logo"), None);
}

#[test]
fn a_path_is_made_relative_as_relpath_does() {
    assert_eq!(
        relative_to(Path::new("/p/assets/logo.svg"), Path::new("/p")),
        "assets/logo.svg"
    );
    assert_eq!(
        relative_to(Path::new("/q/logo.svg"), Path::new("/p")),
        "../q/logo.svg"
    );
    assert_eq!(relative_to(Path::new("/p"), Path::new("/p")), ".");
}
