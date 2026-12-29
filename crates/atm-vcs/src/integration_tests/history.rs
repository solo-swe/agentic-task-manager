use super::*;

#[test]
fn revisions_resolve_to_their_commit_or_tree_and_only_ancestors_are_in_history() {
    let dir = scratch();
    let vcs = init(&dir.0);
    write(&vcs, "a.txt", "a");
    let first = commit_all(&vcs, "first");
    let tree = object(&git(&dir.0, &["rev-parse", "HEAD^{tree}"]));
    assert_eq!(vcs.resolve(&r("main")), Some(first.clone()));
    assert_eq!(vcs.resolve_tree(&Rev::of(&first)), Some(tree.clone()));
    assert_eq!(
        vcs.resolve_tree(&Rev::of(&tree)),
        Some(tree.clone()),
        "a tree is its own"
    );
    assert_eq!(vcs.resolve(&Rev::of(&tree)), None, "a tree is no commit");
    assert_eq!(vcs.resolve(&r("no-such-branch")), None);
    git(&dir.0, &["checkout", "-q", "-b", "side"]);
    write(&vcs, "b.txt", "b");
    let side = commit_all(&vcs, "side");
    git(&dir.0, &["checkout", "-q", "main"]);
    assert!(vcs.in_history(&Rev::of(&first)));
    assert!(!vcs.in_history(&Rev::of(&side)), "on another branch");
    assert!(!vcs.in_history(&r("no-such-commit")));
}

#[test]
fn a_commit_descends_from_another_as_git_says_and_the_fake_says_the_same() {
    let dir = scratch();
    let vcs = init(&dir.0);
    let mut fake = crate::fake::FakeRepository::default();
    let mut real = std::collections::HashMap::new();
    for name in ["a", "b", "c"] {
        write(&vcs, &format!("{name}.txt"), name);
        real.insert(name, commit_all(&vcs, name));
        fake.commit_on_head(
            name,
            name,
            &[(&format!("{name}.txt"), Some(name.as_bytes()))],
        );
    }
    git(
        &dir.0,
        &["checkout", "-q", "-b", "side", real["a"].as_str()],
    );
    write(&vcs, "x.txt", "x");
    real.insert("x", commit_all(&vcs, "x"));
    fake.commit("x", &[("x.txt", b"x")]);
    fake.commits
        .get_mut(&crate::fake::id("x"))
        .expect("x")
        .parent = Some(crate::fake::id("a"));
    let fake = fake.handle();
    for ancestor in ["a", "b", "c", "x"] {
        for descendant in ["a", "b", "c", "x"] {
            let by_git = vcs
                .is_ancestor(&Rev::of(&real[ancestor]), &Rev::of(&real[descendant]))
                .unwrap();
            let by_fake = fake.is_ancestor(&r(ancestor), &r(descendant)).unwrap();
            assert_eq!(by_fake, by_git, "{ancestor} in {descendant}'s history");
        }
    }
    let gone = "0123456789abcdef0123456789abcdef01234567";
    assert!(vcs.is_ancestor(&r(gone), &Rev::of(&real["c"])).is_err());
    assert!(fake.is_ancestor(&r(gone), &r("c")).is_err());
}

#[test]
fn a_commits_submodules_are_its_trees_links_and_the_fake_lists_the_same() {
    let dir = scratch();
    let vcs = init(&dir.0);
    let mut fake = crate::fake::FakeRepository::default();
    let mut real = std::collections::HashMap::new();
    let s1 = crate::fake::id("s1");
    let s2 = crate::fake::id("s2");
    let v1 = crate::fake::id("v1");
    let link = |path: &str, to: &ObjectId| {
        git(
            &dir.0,
            &[
                "update-index",
                "--add",
                "--cacheinfo",
                &format!("160000,{to},{path}"),
            ],
        );
    };
    let commit_index = |message: &str| {
        git(&dir.0, &["commit", "-q", "-m", message]);
        object(&git(&dir.0, &["rev-parse", "HEAD"]))
    };
    write(&vcs, "a.txt", "a");
    git(&dir.0, &["add", "a.txt"]);
    real.insert("base", commit_index("base"));
    fake.commit_on_head("base", "base", &[("a.txt", Some(b"a"))]);
    link("lib", &s1);
    real.insert("add", commit_index("add"));
    fake.point_submodule("add", "lib", Some(s1.clone()));
    link("vendor/deep/x", &v1);
    real.insert("deep", commit_index("deep"));
    fake.point_submodule("deep", "vendor/deep/x", Some(v1));
    write(&vcs, "a.txt", "b");
    git(&dir.0, &["add", "a.txt"]);
    real.insert("edit", commit_index("edit"));
    fake.commit_on_head("edit", "edit", &[("a.txt", Some(b"b"))]);
    link("lib", &s2);
    real.insert("move", commit_index("move"));
    fake.point_submodule("move", "lib", Some(s2));
    git(&dir.0, &["rm", "-q", "--cached", "vendor/deep/x"]);
    real.insert("remove", commit_index("remove"));
    fake.point_submodule("remove", "vendor/deep/x", None);
    let fake = fake.handle();
    for name in ["base", "add", "deep", "edit", "move", "remove"] {
        let by_git = vcs.submodules_at(&Rev::of(&real[name])).unwrap();
        let by_fake = fake.submodules_at(&r(name)).unwrap();
        assert_eq!(by_fake, by_git, "{name}");
    }
    assert_eq!(vcs.submodules_at(&Rev::of(&real["deep"])).unwrap().len(), 2);
    let tree = vcs.tree_of(&Rev::of(&real["deep"])).unwrap();
    assert_eq!(
        vcs.submodules_at(&Rev::of(&tree)).unwrap(),
        vcs.submodules_at(&Rev::of(&real["deep"])).unwrap()
    );
    let gone = "0123456789abcdef0123456789abcdef01234567";
    assert!(vcs.submodules_at(&r(gone)).is_err());
    assert!(fake.submodules_at(&r(gone)).is_err());
}

#[test]
fn a_ranges_commits_are_listed_oldest_first_with_their_messages() {
    let dir = scratch();
    let vcs = init(&dir.0);
    write(&vcs, "a.txt", "a");
    let base = commit_all(&vcs, "base");
    write(&vcs, "a.txt", "b");
    let one = commit_all(&vcs, "feat(ATM-1): one\n\nIts body, over\ntwo lines");
    write(&vcs, "a.txt", "c");
    let two = commit_all(&vcs, "feat(ATM-2): two");
    assert_eq!(
        vcs.commits_between(&Rev::of(&base), &Rev::of(&two))
            .unwrap(),
        [
            (
                one.clone(),
                "feat(ATM-1): one\n\nIts body, over\ntwo lines".to_string()
            ),
            (two.clone(), "feat(ATM-2): two".to_string()),
        ]
    );
    assert_eq!(
        vcs.commits_between(&Rev::of(&two), &Rev::of(&two)).unwrap(),
        []
    );
    assert!(vcs.commits_between(&r("no-such"), &Rev::of(&two)).is_err());
}

#[test]
fn a_ranges_commit_records_name_their_parents_and_files_a_merge_from_each_parent() {
    let dir = scratch();
    let vcs = init(&dir.0);
    write(&vcs, "a.txt", "a");
    write(&vcs, "b.txt", "b");
    let base = commit_all(&vcs, "base");
    write(&vcs, "a.txt", "one");
    let one = commit_all(&vcs, "feat(ATM-1): one\n\nbody");
    git(&dir.0, &["checkout", "-q", "-b", "side", base.as_str()]);
    write(&vcs, "dir/c d.txt", "c");
    git(&dir.0, &["rm", "-q", "b.txt"]);
    let side = commit_all(&vcs, "feat(ATM-2): side");
    git(&dir.0, &["checkout", "-q", "main"]);
    git(
        &dir.0,
        &["merge", "-q", "--no-ff", "-m", "Merge side", "side"],
    );
    let merge = object(&git(&dir.0, &["rev-parse", "HEAD"]));
    let records = vcs
        .commit_records(&Rev::of(&base), &Rev::of(&merge))
        .unwrap();
    let paths = |names: &[&str]| -> Vec<atm_common::ProjectPath> {
        names
            .iter()
            .map(|n| atm_common::ProjectPath::parse(n).unwrap())
            .collect()
    };
    let by_id = |id: &ObjectId| records.iter().find(|r| &r.id == id).unwrap();
    assert_eq!(records.len(), 3);
    assert_eq!(records.last().unwrap().id, merge, "oldest first");
    assert_eq!(by_id(&one).parents, std::slice::from_ref(&base));
    assert_eq!(by_id(&one).message, "feat(ATM-1): one\n\nbody");
    assert_eq!(by_id(&one).paths, paths(&["a.txt"]));
    assert_eq!(by_id(&side).paths, paths(&["b.txt", "dir/c d.txt"]));
    assert_eq!(by_id(&merge).parents, [one.clone(), side.clone()]);
    let mut merged = by_id(&merge).paths.clone();
    merged.sort();
    assert_eq!(merged, paths(&["a.txt", "b.txt", "dir/c d.txt"]));
    assert!(vcs.commit_records(&r("no-such"), &Rev::of(&merge)).is_err());
}

#[test]
fn a_commits_author_and_time_are_as_git_records_them() {
    let dir = scratch();
    let vcs = init(&dir.0);
    write(&vcs, "a.txt", "a");
    git(&dir.0, &["add", "-A"]);
    git(
        &dir.0,
        &[
            "commit",
            "-q",
            "-m",
            "one",
            "--author=Ann Smith <ann@example.com>",
            "--date=2026-12-01T11:00:00+01:00",
        ],
    );
    let commit = object(&git(&dir.0, &["rev-parse", "HEAD"]));
    let author = vcs.author(&Rev::of(&commit)).unwrap();
    assert_eq!(author.person.name(), "Ann Smith");
    assert_eq!(author.person.email(), Some("ann@example.com"));
    assert_eq!(
        author.at,
        atm_common::Instant::parse("2026-12-01T10:00:00Z").unwrap()
    );
    assert!(vcs.author(&r("no-such")).is_err());
}

#[test]
fn the_commit_first_adding_a_file_is_the_oldest_in_heads_history() {
    let dir = scratch();
    let vcs = init(&dir.0);
    assert_eq!(vcs.first_commit_adding("a.md"), None, "no commit yet");
    write(&vcs, "a.md", "one");
    let added = commit_all(&vcs, "add");
    write(&vcs, "a.md", "two");
    commit_all(&vcs, "change");
    assert_eq!(vcs.first_commit_adding("a.md"), Some(added.clone()));
    git(&dir.0, &["rm", "-q", "a.md"]);
    commit_all(&vcs, "remove");
    write(&vcs, "a.md", "three");
    commit_all(&vcs, "again");
    assert_eq!(vcs.first_commit_adding("a.md"), Some(added));
    for other in ["missing.md", "-a.md", "*.md"] {
        assert_eq!(vcs.first_commit_adding(other), None, "{other}");
    }
}
