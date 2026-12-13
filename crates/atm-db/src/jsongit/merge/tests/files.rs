//! The merge driver on its files: git's three files, read and written in a folder of the test's own. The merge
//! itself, on values, is the tests above.

use super::*;

fn write(dir: &Path, name: &str, text: &str) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn the_merge_driver_writes_the_merged_file_over_ours_and_returns_the_conflicts() {
    let dir = atm_common::test_dir::TestDir::new();
    let base = write(
        dir.path(),
        "base",
        r#"{"tasks": [{"id": "T-1", "name": "a"}]}"#,
    );
    let ours = write(
        dir.path(),
        "ours",
        r#"{"tasks": [{"id": "T-1", "name": "b"}]}"#,
    );
    let theirs = write(
        dir.path(),
        "theirs",
        r#"{"tasks": [{"id": "T-1", "name": "c"}, {"id": "T-2"}]}"#,
    );
    let conflicts = merge_files(&base, &ours, &theirs).unwrap();
    assert_eq!(conflicts, ["T-1: both branches changed name"]);
    let text = std::fs::read_to_string(&ours).unwrap();
    assert!(text.ends_with('\n'));
    let written: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        written,
        json!({"tasks": [{"id": "T-1", "name": "b"}, {"id": "T-2"}]})
    );
}

#[test]
fn the_merge_driver_reads_an_empty_base_as_a_file_added_on_both_branches() {
    let dir = atm_common::test_dir::TestDir::new();
    let base = write(dir.path(), "base", "");
    let ours = write(dir.path(), "ours", r#"{"tasks": [{"id": "T-1"}]}"#);
    let theirs = write(dir.path(), "theirs", r#"{"tasks": [{"id": "T-2"}]}"#);
    assert_eq!(
        merge_files(&base, &ours, &theirs).unwrap(),
        Vec::<String>::new()
    );
    let written: Value = serde_json::from_str(&std::fs::read_to_string(&ours).unwrap()).unwrap();
    assert_eq!(written["tasks"], json!([{"id": "T-1"}, {"id": "T-2"}]));
}

#[test]
fn the_merge_driver_refuses_a_side_that_is_not_task_data_and_leaves_ours_alone() {
    let good = r#"{"tasks": []}"#;
    // (which side is bad, its text: None for a missing file)
    for (side, bad) in [
        (0, Some("{not json")),
        (1, Some("[1, 2]")),
        (2, Some(r#"{"tasks": {}}"#)),
        (1, None),
        (2, None),
    ] {
        let dir = atm_common::test_dir::TestDir::new();
        let paths: Vec<_> = ["base", "ours", "theirs"]
            .iter()
            .enumerate()
            .map(|(i, name)| match (i == side, bad) {
                (true, None) => dir.path().join(name),
                (true, Some(text)) => write(dir.path(), name, text),
                (false, _) => write(dir.path(), name, good),
            })
            .collect();
        let error = merge_files(&paths[0], &paths[1], &paths[2]).unwrap_err();
        assert!(
            error.to_string().contains("resolve the conflict by hand"),
            "{side} {bad:?}: {error}"
        );
        let ours_now = std::fs::read_to_string(&paths[1]).ok();
        let ours_before = if side == 1 {
            bad.map(str::to_string)
        } else {
            Some(good.to_string())
        };
        assert_eq!(ours_now, ours_before, "{side} {bad:?}");
    }
}
