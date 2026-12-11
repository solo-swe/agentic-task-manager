//! The viewer's rules for reading a file (ATM-918), on a fake repository: which files it reads, from the working copy
//! and at a revision, and what it says of each. The same reads through git are `integration_tests`.

use serde_json::json;

use crate::served::{document_stamp, read_document, read_document_at, read_image, read_image_at};
use crate::*;
use atm_vcs::fake::{FakeRepository, WorkingCopyFile, id};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";

#[test]
fn a_working_copy_file_is_read_with_its_size_time_tracking_commit_and_submodule() {
    let mut vcs = FakeRepository::with_files(&[("a.md", "# A\n"), ("lib/b.rs", "fn b() {}\n")]);
    vcs.submodules.push(("lib".into(), None));
    vcs.file("a.md").tracked = false;
    let read = read_document(Some(&vcs.handle()), "a.md").unwrap();
    assert_eq!(read["document"], json!("# A\n"));
    assert_eq!(read["bytes"], json!(4));
    assert_eq!(read["modified_at"], json!("2026-05-01T08:00:00Z"));
    assert_eq!(read["tracked"], json!(false));
    assert_eq!(read["commit"], json!(id("HEAD")));
    assert_eq!(read["submodule"], json!(null));
    let in_lib = read_document(Some(&vcs.handle()), "lib/b.rs").unwrap();
    assert_eq!(
        in_lib["submodule"],
        json!({"path": "lib", "commit": id("lib"), "repository": null})
    );
    assert_eq!(
        (in_lib["kind"].as_str(), in_lib["language"].as_str()),
        (Some("code"), Some("rust"))
    );
    assert_eq!(
        document_stamp(Some(&vcs.handle()), "a.md").unwrap(),
        atm_common::FileStamp {
            size: 4,
            modified: 1_777_622_400_000_000_000
        }
    );
}

#[test]
fn a_file_that_isnt_a_regular_one_there_or_that_git_ignores_isnt_read() {
    let mut vcs = FakeRepository::with_files(&[("a.md", "x"), ("b.md", "y")]);
    vcs.file("a.md").not_regular = true;
    vcs.file("b.md").ignored = true;
    for (path, expected) in [
        ("a.md", "a.md: not in the project"),
        ("none.md", "none.md: not in the project"),
        ("b.md", "b.md: git ignores it, so it isn't shown"),
    ] {
        let refused = read_document(Some(&vcs.handle()), path).unwrap_err();
        assert_eq!(refused.to_string(), expected);
        assert_eq!(
            document_stamp(Some(&vcs.handle()), path)
                .unwrap_err()
                .to_string(),
            expected
        );
    }
}

#[test]
fn a_document_up_to_1_mb_and_an_image_up_to_5_mb_are_read_and_larger_ones_refused() {
    let mut vcs = FakeRepository::default();
    let sized = |bytes: usize| WorkingCopyFile {
        data: [PNG, &vec![b'x'; bytes - PNG.len()]].concat(),
        ..WorkingCopyFile::default()
    };
    for (path, at_limit) in [("a.txt", 1_000_000), ("a.png", 5_000_000)] {
        vcs.working.insert(path.into(), sized(at_limit));
        assert!(document_stamp(Some(&vcs.handle()), path).is_ok(), "{path}");
        vcs.working.insert(path.into(), sized(at_limit + 1));
        let refused = document_stamp(Some(&vcs.handle()), path).unwrap_err();
        assert!(matches!(refused, Error::TooLarge(_)), "{path}");
        assert_eq!(
            refused.to_string(),
            format!("{path}: larger than {} MB", at_limit / 1_000_000)
        );
    }
}

#[test]
fn an_image_is_served_only_when_it_is_one_and_its_bytes_say_so() {
    let mut vcs = FakeRepository::with_files(&[("a.md", "# A")]);
    vcs.file("logo.png").data = PNG.to_vec();
    vcs.file("fake.png").data = b"not a png".to_vec();
    assert_eq!(
        read_image(Some(&vcs.handle()), "logo.png").unwrap(),
        (PNG.to_vec(), "image/png")
    );
    assert_eq!(
        read_image(Some(&vcs.handle()), "a.md")
            .unwrap_err()
            .to_string(),
        "a.md: only images are served as files"
    );
    assert_eq!(
        read_image(Some(&vcs.handle()), "fake.png")
            .unwrap_err()
            .to_string(),
        "fake.png: isn't the image its name says"
    );
    // Shown in the viewer as what it is
    assert_eq!(
        read_document(Some(&vcs.handle()), "fake.png").unwrap()["kind"],
        json!("binary")
    );
}

#[test]
fn a_file_at_a_revision_is_read_as_the_commit_has_it_naming_the_commit() {
    let mut vcs = FakeRepository::with_files(&[("a.md", "# Now")]);
    vcs.commit("first", &[("a.md", b"# Then\n")]);
    let read = read_document_at(Some(&vcs.handle()), id("first").as_str(), "a.md").unwrap();
    assert_eq!(read["document"], json!("# Then\n"));
    assert_eq!(read["commit"], json!(id("first")));
    assert_eq!(read["revision"], json!(id("first")));
    assert_eq!(
        (read["tracked"].clone(), read["modified_at"].clone()),
        (json!(true), json!(null))
    );
}

#[test]
fn a_file_in_a_tree_is_read_with_no_commit() {
    let mut vcs = FakeRepository::default();
    let tree = id("a tree");
    vcs.trees.insert(
        tree.clone(),
        [("a.md".to_owned(), b"# Tree\n".to_vec())].into(),
    );
    let read = read_document_at(Some(&vcs.handle()), tree.as_str(), "a.md").unwrap();
    assert_eq!(read["document"], json!("# Tree\n"));
    assert_eq!(
        (read["commit"].clone(), read["revision"].clone()),
        (json!(null), json!(tree))
    );
}

#[test]
fn a_revision_the_project_hasnt_is_looked_for_in_the_submodule_the_file_is_in() {
    let mut lib = FakeRepository::default();
    lib.commit("lib-head", &[("a.md", b"# In lib\n")]);
    let mut vcs = FakeRepository::default();
    vcs.submodules.push(("lib".into(), Some(lib)));
    let sha = id("lib-head");
    let read = read_document_at(Some(&vcs.handle()), sha.as_str(), "lib/a.md").unwrap();
    assert_eq!(
        (read["document"].clone(), read["path"].clone()),
        (json!("# In lib\n"), json!("lib/a.md"))
    );
    // Neither the project's nor the submodule's
    let nowhere = id("nowhere");
    for (revision, path, expected) in [
        (&sha, "a.md", format!("{sha}: no such commit")),
        (
            &sha,
            "lib/none.md",
            "lib/none.md: not a file in ".to_owned() + sha.as_str(),
        ),
        (&nowhere, "lib/a.md", format!("{nowhere}: no such commit")),
    ] {
        let refused = read_document_at(Some(&vcs.handle()), revision.as_str(), path).unwrap_err();
        assert!(matches!(refused, Error::NotFound(_)));
        assert_eq!(refused.to_string(), expected);
    }
}

#[test]
fn a_file_at_a_revision_passes_the_working_copys_checks() {
    let mut vcs = FakeRepository::default();
    let big = [PNG, &vec![b'x'; 5_000_000]].concat();
    vcs.commit(
        "c",
        &[
            ("ignored.log", b"x"),
            ("a.txt", &vec![b'x'; 1_000_001]),
            ("big.png", &big),
            ("a.md", b"# A"),
        ],
    );
    vcs.file("ignored.log").ignored = true;
    let c = id("c");
    let read = |path: &str| {
        read_document_at(Some(&vcs.handle()), c.as_str(), path)
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        read("ignored.log"),
        "ignored.log: git ignores it, so it isn't shown"
    );
    assert_eq!(read("a.txt"), "a.txt: larger than 1 MB");
    assert_eq!(read("big.png"), "big.png: larger than 5 MB");
    // A revision is a commit's name, never an option
    let invalid = read_document_at(Some(&vcs.handle()), "--output=x", "a.md").unwrap_err();
    assert!(matches!(invalid, Error::Invalid(_)), "{invalid}");
    assert_eq!(
        read_image_at(Some(&vcs.handle()), c.as_str(), "a.md")
            .unwrap_err()
            .to_string(),
        "a.md: only images are served as files"
    );
}

#[test]
fn an_image_at_a_revision_is_its_bytes_only_when_they_are_the_image() {
    let mut vcs = FakeRepository::default();
    vcs.commit("c", &[("logo.png", PNG), ("fake.png", b"nope")]);
    let c = id("c");
    assert_eq!(
        read_image_at(Some(&vcs.handle()), c.as_str(), "logo.png").unwrap(),
        (PNG.to_vec(), "image/png")
    );
    assert_eq!(
        read_image_at(Some(&vcs.handle()), c.as_str(), "fake.png")
            .unwrap_err()
            .to_string(),
        "fake.png: isn't the image its name says"
    );
}
