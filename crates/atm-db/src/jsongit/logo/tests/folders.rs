//! Logos in a test's own project folder: each type found, the files refused (outside, missing, too large, linked), the
//! one `meta.logo` names, and the first of the usual places.

use std::path::Path;

use serde_json::{Map, Value, json};

use super::super::{Logo, find_logo, logo_file};
use crate::test_dir::TestDir;

fn put(root: &Path, relative: &str, bytes: usize) {
    let file = root.join(relative);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, vec![b'x'; bytes]).unwrap();
}

fn meta(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        other => panic!("not an object: {other}"),
    }
}

#[test]
fn a_logo_is_one_of_four_image_types_by_extension_whatever_its_case() {
    let project = TestDir::new();
    for (name, content_type) in [
        ("a.svg", "image/svg+xml"),
        ("b.PNG", "image/png"),
        ("c.webp", "image/webp"),
        ("d.ico", "image/x-icon"),
    ] {
        put(project.path(), name, 1);
        let (file, found) = logo_file(project.path(), name).unwrap();
        assert_eq!(found, content_type, "{name}");
        assert_eq!(file, project.path().join(name));
    }
}

#[test]
fn a_logo_path_that_is_empty_not_an_image_outside_missing_or_too_large_is_refused_with_code_2() {
    let project = TestDir::new();
    put(project.path(), "logo.jpg", 1);
    put(project.path(), "logo", 1);
    put(project.path(), "big.png", 512 * 1024 + 1);
    put(project.path(), "limit.png", 512 * 1024);
    std::fs::create_dir_all(project.path().join("folder.svg")).unwrap();
    assert!(
        logo_file(project.path(), "limit.png").is_ok(),
        "at the limit"
    );
    let outside = TestDir::new();
    put(outside.path(), "logo.svg", 1);
    let escape = format!(
        "../{}/logo.svg",
        outside.path().file_name().unwrap().to_string_lossy()
    );
    // (the path, the message)
    for (path, message) in [
        ("", "no logo path given".to_string()),
        ("  ", "no logo path given".to_string()),
        (
            "logo.jpg",
            "logo.jpg: a logo is an SVG, PNG, WebP or ICO image".to_string(),
        ),
        (
            "logo",
            "logo: a logo is an SVG, PNG, WebP or ICO image".to_string(),
        ),
        (
            "a.png/logo",
            "a.png/logo: a logo is an SVG, PNG, WebP or ICO image".to_string(),
        ),
        ("missing.svg", "missing.svg: no such file".to_string()),
        ("folder.svg", "folder.svg: no such file".to_string()),
        (
            "no/folder/missing.svg",
            "no/folder/missing.svg: no such file".to_string(),
        ),
        (
            "big.png",
            "big.png: the logo is larger than 512 KB".to_string(),
        ),
        (
            escape.as_str(),
            format!("{escape}: the logo must be inside the project folder"),
        ),
        (
            "../missing.svg",
            "../missing.svg: the logo must be inside the project folder".to_string(),
        ),
    ] {
        let error = logo_file(project.path(), path).unwrap_err();
        assert_eq!(error.to_string(), message, "{path:?}");
        assert_eq!(error.code(), 2, "{path:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_logo_linked_from_outside_the_project_is_refused() {
    let (project, outside) = (TestDir::new(), TestDir::new());
    put(outside.path(), "logo.svg", 1);
    std::os::unix::fs::symlink(
        outside.path().join("logo.svg"),
        project.path().join("logo.svg"),
    )
    .unwrap();
    let error = logo_file(project.path(), "logo.svg").unwrap_err();
    assert_eq!(
        error.to_string(),
        "logo.svg: a logo isn't read through a symbolic link"
    );
    // ATM-671 (audit H7): a link inside the project is refused too, as the files route refuses it, and so is
    // git's own folder, in any case
    put(project.path(), "real.svg", 1);
    std::os::unix::fs::symlink(
        project.path().join("real.svg"),
        project.path().join("alias.svg"),
    )
    .unwrap();
    assert!(
        logo_file(project.path(), "alias.svg")
            .unwrap_err()
            .to_string()
            .contains("symbolic link")
    );
    assert!(logo_file(project.path(), "real.svg").is_ok());
    assert!(
        logo_file(project.path(), "./real.svg").is_ok(),
        "a `.` on the way"
    );
    for in_git in [
        ".git/logo.svg",
        ".GIT/logo.svg",
        "a/.agentic-task-manager/logo.svg",
    ] {
        assert!(
            logo_file(project.path(), in_git)
                .unwrap_err()
                .to_string()
                .contains("own folders"),
            "{in_git}"
        );
    }
}

#[test]
fn the_logo_meta_logo_names_wins_and_an_unusable_one_means_no_logo() {
    let project = TestDir::new();
    put(project.path(), "logo.svg", 1);
    put(project.path(), "brand/mark.png", 1);
    let set = find_logo(project.path(), &meta(json!({"logo": "brand/mark.png"}))).unwrap();
    assert_eq!(
        set,
        Logo {
            path: "brand/mark.png".into(),
            file: project.path().join("brand/mark.png"),
            content_type: "image/png",
            source: "set",
        }
    );
    assert_eq!(
        find_logo(project.path(), &meta(json!({"logo": "missing.png"}))),
        None
    );
    // An empty `meta.logo` counts as not set
    let found = find_logo(project.path(), &meta(json!({"logo": ""}))).unwrap();
    assert_eq!((found.path.as_str(), found.source), ("logo.svg", "found"));
}

#[test]
fn without_meta_logo_the_first_usable_file_of_the_usual_places_is_the_logo() {
    let project = TestDir::new();
    assert_eq!(find_logo(project.path(), &Map::new()), None);
    // Each one found while it is the first there; a too-large one is passed over
    put(project.path(), "assets/logo.ico", 1);
    put(project.path(), "public/favicon.png", 1);
    put(project.path(), ".github/logo.webp", 1);
    put(project.path(), ".github/logo.svg", 512 * 1024 + 1);
    let first = |root: &Path| find_logo(root, &Map::new()).map(|l| l.path);
    assert_eq!(first(project.path()).as_deref(), Some(".github/logo.webp"));
    put(project.path(), "logo.png", 1);
    assert_eq!(first(project.path()).as_deref(), Some("logo.png"));
    put(project.path(), "logo.svg", 1);
    assert_eq!(first(project.path()).as_deref(), Some("logo.svg"));
}
