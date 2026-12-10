//! The IDs' rules, each side of each limit, and their text in and out.

use super::{ProjectId, WorkspaceId};

#[test]
fn a_workspace_id_is_letters_digits_dot_underscore_dash_not_starting_with_a_dot() {
    let longest = "a".repeat(64);
    for ok in [
        "default",
        "work",
        "a",
        "W-1.x_y",
        "-x",
        "_x",
        longest.as_str(),
    ] {
        assert_eq!(WorkspaceId::parse(ok).unwrap().as_str(), ok);
    }
    let too_long = "a".repeat(65);
    for bad in [
        "",
        ".order",
        ".",
        "a/b",
        "../x",
        "a b",
        "é",
        too_long.as_str(),
    ] {
        let error = WorkspaceId::parse(bad).unwrap_err().to_string();
        assert!(error.contains("isn't a workspace ID"), "{bad}: {error}");
    }
}

#[test]
fn a_project_id_may_start_with_a_dot_but_has_the_same_characters() {
    for ok in ["web-1", ".hidden", "p3fd6ac0", &"a".repeat(64)] {
        assert_eq!(ProjectId::parse(ok).unwrap().as_str(), ok);
    }
    for bad in ["", "a/b", "a b", "~x", &"a".repeat(65)] {
        let error = ProjectId::parse(bad).unwrap_err().to_string();
        assert!(error.contains("isn't a project ID"), "{bad}: {error}");
    }
}

#[test]
fn default_is_the_one_workspace_that_is_always_there() {
    assert!(WorkspaceId::default_workspace().is_default());
    assert_eq!(
        WorkspaceId::default_workspace().as_str(),
        WorkspaceId::DEFAULT
    );
    assert!(!WorkspaceId::parse("work").unwrap().is_default());
}

#[test]
fn an_id_reads_and_writes_as_its_text_and_refuses_one_that_isnt_one() {
    let work = WorkspaceId::parse("work").unwrap();
    assert_eq!(work.to_string(), "work");
    assert_eq!(work, *"work");
    assert_eq!(work, "work");
    assert_eq!(work, "work".to_string());
    // Laid out as its text is: a width and an alignment hold
    assert_eq!(format!("[{work:<6}][{work:>6}]"), "[work  ][  work]");
    assert_eq!(
        serde_json::to_value(&work).unwrap(),
        serde_json::json!("work")
    );
    let read: ProjectId = serde_json::from_value(serde_json::json!("web-1")).unwrap();
    assert_eq!(read.as_ref(), "web-1");
    assert!(serde_json::from_value::<WorkspaceId>(serde_json::json!(".x")).is_err());
    assert!(serde_json::from_value::<ProjectId>(serde_json::json!(1)).is_err());
}
