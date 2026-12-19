//! ADR-018 §4.3 and §11.1: the fake repository's blame of a range, each case a row. A row writes each line of the file
//! at `to` as `commit:path:line` where it came from, or `-` for a boundary line.

use super::super::{FakeRepository, id};
use crate::{Rev, VersionControl};

use atm_common::ProjectPath;

fn path(p: &str) -> ProjectPath {
    ProjectPath::parse(p).unwrap()
}

fn r(name: &str) -> Rev {
    Rev::new(name).unwrap()
}

/// The names of the commits a row may name
const NAMES: &[&str] = &["base", "two", "three", "moved", "four", "added", "root"];

/// `vcs`'s blame of `file` over `from..to`, as a row
fn row(vcs: &dyn VersionControl, from: &str, to: &str, file: &str) -> Vec<String> {
    vcs.blame(&r(from), &r(to), &path(file))
        .unwrap()
        .iter()
        .enumerate()
        .map(|(n, line)| {
            assert_eq!(line.line.0 as usize, n + 1, "numbered from 1, in order");
            line.origin.as_ref().map_or_else(
                || "-".to_owned(),
                |o| {
                    let name = NAMES.iter().find(|name| id(name) == o.commit).unwrap();
                    format!("{name}:{}:{}", o.path, o.line.0)
                },
            )
        })
        .collect()
}

/// `base` adds a.md (1 2 3); `two` changes line 2; `three` changes it again and adds 4; `moved` renames a.md to
/// b.md; `four` adds a line on top; `added` adds c.md
fn history() -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.md", Some(b"1\n2\n3\n"))]);
    repo.commit_on_head("two", "two", &[("a.md", Some(b"1\ntwo\n3\n"))]);
    repo.commit_on_head("three", "three", &[("a.md", Some(b"1\nthree\n3\n4\n"))]);
    repo.commit_on_head(
        "moved",
        "moved",
        &[("a.md", None), ("b.md", Some(b"1\nthree\n3\n4\n"))],
    );
    repo.commit_on_head("four", "four", &[("b.md", Some(b"0\n1\nthree\n3\n4\n"))]);
    repo.commit_on_head("added", "added", &[("c.md", Some(b"c\n"))]);
    repo
}

#[test]
fn each_line_is_the_last_commit_in_the_range_to_change_it_and_older_ones_are_boundary_lines() {
    let vcs = history().handle();
    let cases: &[(&str, &str, &str, &[&str])] = &[
        // nothing in the range: every line a boundary line
        ("base", "base", "a.md", &["-", "-", "-"]),
        ("base", "two", "a.md", &["-", "two:a.md:2", "-"]),
        // changed by two commits: the last
        (
            "base",
            "three",
            "a.md",
            &["-", "three:a.md:2", "-", "three:a.md:4"],
        ),
        // the range starting later: what came before it is the boundary's
        (
            "two",
            "three",
            "a.md",
            &["-", "three:a.md:2", "-", "three:a.md:4"],
        ),
        ("three", "three", "a.md", &["-", "-", "-", "-"]),
        // a rename followed: each line where it came from, at its old path
        (
            "base",
            "moved",
            "b.md",
            &["-", "three:a.md:2", "-", "three:a.md:4"],
        ),
        // a line put on top: the ones under it found at their old numbers
        (
            "base",
            "four",
            "b.md",
            &["four:b.md:1", "-", "three:a.md:2", "-", "three:a.md:4"],
        ),
        // a file added in the range: every line its commit's
        ("base", "added", "c.md", &["added:c.md:1"]),
        ("four", "added", "c.md", &["added:c.md:1"]),
    ];
    for (from, to, file, expected) in cases {
        assert_eq!(row(&*vcs, from, to, file), *expected, "{from}..{to} {file}");
    }
}

#[test]
fn a_range_reaching_the_root_gives_the_roots_lines_to_it() {
    // `root` isn't in `elsewhere`'s history: blaming from it, nothing is a boundary line
    let mut repo = FakeRepository::default();
    repo.commit_on_head("root", "root", &[("a.md", Some(b"1\n2\n"))]);
    repo.commit_on_head("two", "two", &[("a.md", Some(b"1\ntwo\n"))]);
    repo.commit("elsewhere", &[("x.md", b"x\n")]);
    let vcs = repo.handle();
    assert_eq!(
        row(&*vcs, "elsewhere", "two", "a.md"),
        ["root:a.md:1", "two:a.md:2"]
    );
}

#[test]
fn an_empty_file_a_binary_one_and_a_line_with_no_newline() {
    let mut repo = FakeRepository::default();
    repo.commit_on_head(
        "base",
        "base",
        &[("e.md", Some(b"")), ("bin", Some(b"\0a\nb"))],
    );
    repo.commit_on_head(
        "two",
        "two",
        &[("e.md", Some(b"x")), ("bin", Some(b"\0a\nc"))],
    );
    // the last line given its newline: a change of that line
    repo.commit_on_head("three", "three", &[("e.md", Some(b"x\n"))]);
    let vcs = repo.handle();
    assert_eq!(row(&*vcs, "base", "base", "e.md"), Vec::<String>::new());
    assert_eq!(row(&*vcs, "base", "two", "e.md"), ["two:e.md:1"]);
    assert_eq!(row(&*vcs, "two", "three", "e.md"), ["three:e.md:1"]);
    assert_eq!(row(&*vcs, "base", "two", "bin"), ["-", "two:bin:2"]);
}

#[test]
fn a_file_not_at_to_or_an_end_not_held_is_refused_as_git_refuses_it() {
    let vcs = history().handle();
    let cases = [
        ("base", "base", "b.md", "no such path b.md"),
        ("gone", "two", "a.md", "bad revision 'gone'"),
        ("base", "gone", "a.md", "bad revision 'gone'"),
    ];
    for (from, to, file, says) in cases {
        let refused = vcs.blame(&r(from), &r(to), &path(file)).unwrap_err();
        assert!(
            refused.to_string().contains(says),
            "{from}..{to} {file}: {refused}"
        );
    }
}

#[test]
fn a_submodules_blame_names_its_paths_from_the_projects_root() {
    let project = FakeRepository {
        submodules: vec![("vendor/lib".to_owned(), Some(history()))],
        ..FakeRepository::default()
    };
    let lib = project.handle().submodule_at("vendor/lib").unwrap();
    assert_eq!(
        row(&*lib, "base", "two", "vendor/lib/a.md"),
        ["-", "two:vendor/lib/a.md:2", "-"]
    );
    let refused = lib.blame(&r("base"), &r("two"), &path("a.md")).unwrap_err();
    assert!(
        refused.to_string().contains("isn't in this repository"),
        "{refused}"
    );
}
