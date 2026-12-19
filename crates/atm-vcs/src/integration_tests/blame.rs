//! ADR-018 §4.3: blame of a range as git gives it, and the fake repository giving the same of the same history: each
//! line's commit, path and line, boundary lines, a rename followed, a line put on top, a file added, a file with no
//! last newline, a submodule's paths from the project's root.

use std::collections::HashMap;

use super::*;
use crate::BlameLine;

/// A commit of the history both are given: its name, and each file it changes with its text (none: removed).
struct FixtureCommit {
    name: &'static str,
    files: &'static [(&'static str, Option<&'static str>)],
}

const HISTORY: &[FixtureCommit] = &[
    FixtureCommit {
        name: "base",
        files: &[("a.md", Some("1\n2\n3\n")), ("e.md", Some("e"))],
    },
    FixtureCommit {
        name: "two",
        files: &[("a.md", Some("1\ntwo\n3\n"))],
    },
    FixtureCommit {
        name: "three",
        files: &[("a.md", Some("1\nthree\n3\n4\n")), ("e.md", Some("e\n"))],
    },
    FixtureCommit {
        name: "moved",
        files: &[("a.md", None), ("b.md", Some("1\nthree\n3\n4\n"))],
    },
    FixtureCommit {
        name: "four",
        files: &[("b.md", Some("0\n1\nthree\n3\n4\n"))],
    },
    FixtureCommit {
        name: "added",
        files: &[("c.md", Some("c\n"))],
    },
    FixtureCommit {
        name: "removed",
        files: &[("c.md", None)],
    },
];

/// The history in git at `vcs` and in `fake`: git's commits' IDs by name.
fn build(vcs: &GitVcs, fake: &mut crate::fake::FakeRepository) -> HashMap<String, ObjectId> {
    let mut ids = HashMap::new();
    for FixtureCommit { name, files } in HISTORY {
        for (path, text) in *files {
            match text {
                Some(text) => write(vcs, path, text),
                None => std::fs::remove_file(vcs.root.join(path)).unwrap(),
            }
        }
        ids.insert((*name).to_owned(), commit_all(vcs, name));
        let changed: Vec<(&str, Option<&[u8]>)> = files
            .iter()
            .map(|(path, text)| (*path, text.map(str::as_bytes)))
            .collect();
        fake.commit_on_head(name, name, &changed);
    }
    ids
}

/// The lines with each origin's commit named, as both can be compared
fn named(lines: Vec<BlameLine>, name_of: &dyn Fn(&ObjectId) -> String) -> Vec<String> {
    lines
        .into_iter()
        .map(|line| match line.origin {
            None => format!("{} -", line.line.0),
            Some(o) => format!(
                "{} {}:{}:{}",
                line.line.0,
                name_of(&o.commit),
                o.path,
                o.line.0
            ),
        })
        .collect()
}

/// The reverse blame's lines, each one's last commit and the one that deleted it named, as both can be compared
fn named_reverse(
    lines: Vec<crate::ReverseBlameLine>,
    name_of: &dyn Fn(&ObjectId) -> String,
) -> Vec<String> {
    lines
        .into_iter()
        .map(|line| {
            let by = line
                .deleted_by
                .as_ref()
                .map_or_else(|| "-".to_owned(), name_of);
            let last = &line.last;
            format!(
                "{} {}:{}:{} {by}",
                line.line.0,
                name_of(&last.commit),
                last.path,
                last.line.0
            )
        })
        .collect()
}

#[test]
fn a_ranges_reverse_blame_is_gits_and_the_fake_says_the_same() {
    let dir = scratch();
    let vcs = init(&dir.0);
    let mut fake = crate::fake::FakeRepository::default();
    let ids = build(&vcs, &mut fake);
    let fake = fake.handle();
    let by_git_id = |id: &ObjectId| ids.iter().find(|(_, sha)| *sha == id).unwrap().0.clone();
    let by_fake_id = |id: &ObjectId| {
        HISTORY
            .iter()
            .find(|commit| crate::fake::id(commit.name) == *id)
            .unwrap()
            .name
            .to_owned()
    };
    let cases = [
        ("base", "base", "a.md"),
        ("base", "two", "a.md"),
        ("two", "three", "a.md"),
        ("base", "four", "a.md"),
        ("base", "removed", "a.md"),
        ("added", "removed", "c.md"),
        ("base", "three", "e.md"),
    ];
    for (from, to, file) in cases {
        let file = atm_common::ProjectPath::parse(file).unwrap();
        let by_git = vcs
            .blame_reverse(&Rev::of(&ids[from]), &Rev::of(&ids[to]), &file)
            .unwrap();
        let by_fake = fake.blame_reverse(&r(from), &r(to), &file).unwrap();
        assert_eq!(
            named_reverse(by_fake, &by_fake_id),
            named_reverse(by_git, &by_git_id),
            "{from}..{to} {file}"
        );
    }
    // What both said, for one: line 2 changed right after the start, the others followed through the rename
    let four = vcs
        .blame_reverse(
            &Rev::of(&ids["base"]),
            &Rev::of(&ids["four"]),
            &atm_common::ProjectPath::parse("a.md").unwrap(),
        )
        .unwrap();
    assert_eq!(
        named_reverse(four, &by_git_id),
        ["1 four:b.md:2 -", "2 base:a.md:2 two", "3 four:b.md:4 -"]
    );
}

#[test]
fn a_ranges_blame_is_gits_and_the_fake_says_the_same() {
    let dir = scratch();
    let vcs = init(&dir.0);
    let mut fake = crate::fake::FakeRepository::default();
    let ids = build(&vcs, &mut fake);
    let fake = fake.handle();
    let by_git_id = |id: &ObjectId| ids.iter().find(|(_, sha)| *sha == id).unwrap().0.clone();
    let by_fake_id = |id: &ObjectId| {
        HISTORY
            .iter()
            .find(|commit| crate::fake::id(commit.name) == *id)
            .unwrap()
            .name
            .to_owned()
    };
    let cases = [
        ("base", "base", "a.md"),
        ("base", "two", "a.md"),
        ("base", "three", "a.md"),
        ("two", "three", "a.md"),
        ("base", "moved", "b.md"),
        ("base", "four", "b.md"),
        ("base", "added", "c.md"),
        ("base", "three", "e.md"),
    ];
    for (from, to, file) in cases {
        let file = atm_common::ProjectPath::parse(file).unwrap();
        let by_git = vcs
            .blame(&Rev::of(&ids[from]), &Rev::of(&ids[to]), &file)
            .unwrap();
        let by_fake = fake.blame(&r(from), &r(to), &file).unwrap();
        assert_eq!(
            named(by_fake, &by_fake_id),
            named(by_git, &by_git_id),
            "{from}..{to} {file}"
        );
    }
    // What both said, for one: a rename followed, the line put on top found
    let four = vcs
        .blame(
            &Rev::of(&ids["base"]),
            &Rev::of(&ids["four"]),
            &atm_common::ProjectPath::parse("b.md").unwrap(),
        )
        .unwrap();
    assert_eq!(
        named(four, &by_git_id),
        [
            "1 four:b.md:1",
            "2 -",
            "3 three:a.md:2",
            "4 -",
            "5 three:a.md:4"
        ]
    );
    let gone = atm_common::ProjectPath::parse("gone.md").unwrap();
    assert!(
        vcs.blame(&Rev::of(&ids["base"]), &Rev::of(&ids["four"]), &gone)
            .is_err()
    );
    assert!(fake.blame(&r("base"), &r("four"), &gone).is_err());
}

#[test]
fn a_submodules_blame_names_its_paths_from_the_projects_root_in_git_and_the_fake() {
    let dir = scratch();
    let sub = init(&dir.0.join("sub-origin"));
    let mut lib = crate::fake::FakeRepository::default();
    let ids = build(&sub, &mut lib);
    let vcs = init(&dir.0.join("repo"));
    write(&vcs, "top.md", "t\n");
    commit_all(&vcs, "first");
    git(
        &vcs.root,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "--quiet",
            "add",
            "../sub-origin",
            "lib",
        ],
    );
    commit_all(&vcs, "the submodule");
    let mut project = crate::fake::FakeRepository::default();
    project.submodules = vec![("lib".to_owned(), Some(lib))];
    let file = atm_common::ProjectPath::parse("lib/a.md").unwrap();
    let by_git = vcs
        .submodule_at("lib")
        .unwrap()
        .blame(&Rev::of(&ids["base"]), &Rev::of(&ids["two"]), &file)
        .unwrap();
    let by_fake = project
        .handle()
        .submodule_at("lib")
        .unwrap()
        .blame(&r("base"), &r("two"), &file)
        .unwrap();
    let paths = |lines: &[BlameLine]| -> Vec<Option<String>> {
        lines
            .iter()
            .map(|l| l.origin.as_ref().map(|o| o.path.to_string()))
            .collect()
    };
    assert_eq!(paths(&by_git), [None, Some("lib/a.md".to_owned()), None]);
    assert_eq!(paths(&by_fake), paths(&by_git));
}
