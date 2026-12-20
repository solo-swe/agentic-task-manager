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

/// `vcs`'s line origins of `file` at `at`, as a row of `commit:path:line`
fn origins_row(vcs: &dyn VersionControl, at: &str, file: &str) -> Vec<String> {
    vcs.line_origins(&r(at), &path(file))
        .unwrap()
        .iter()
        .map(|o| {
            let name = NAMES.iter().find(|name| id(name) == o.commit).unwrap();
            format!("{name}:{}:{}", o.path, o.line.0)
        })
        .collect()
}

#[test]
fn each_lines_origin_is_the_last_commit_to_change_it_back_to_the_files_first() {
    let vcs = history().handle();
    let cases: &[(&str, &str, &[&str])] = &[
        // the commit that added the file: every line its own
        (
            "base",
            "a.md",
            &["base:a.md:1", "base:a.md:2", "base:a.md:3"],
        ),
        // one line changed: it, the others the first commit's
        ("two", "a.md", &["base:a.md:1", "two:a.md:2", "base:a.md:3"]),
        // changed twice, and a line added: the last change
        (
            "three",
            "a.md",
            &["base:a.md:1", "three:a.md:2", "base:a.md:3", "three:a.md:4"],
        ),
        // through a rename: at the old path
        (
            "four",
            "b.md",
            &[
                "four:b.md:1",
                "base:a.md:1",
                "three:a.md:2",
                "base:a.md:3",
                "three:a.md:4",
            ],
        ),
        // a file added later, on top of others
        ("added", "c.md", &["added:c.md:1"]),
    ];
    for (at, file, expected) in cases {
        assert_eq!(origins_row(&*vcs, at, file), *expected, "{at} {file}");
    }
}

/// ADR-018 §4.7: the working copy's lines, each where `HEAD`'s history put it, or none when it isn't committed yet
#[test]
fn the_working_copy_s_lines_are_head_s_origins_and_none_where_not_committed() {
    let shown = |origins: Vec<Option<crate::LineOrigin>>| -> Vec<String> {
        origins
            .iter()
            .map(|o| {
                o.as_ref().map_or_else(
                    || "-".to_owned(),
                    |o| {
                        let name = NAMES.iter().find(|name| id(name) == o.commit).unwrap();
                        format!("{name}:{}:{}", o.path, o.line.0)
                    },
                )
            })
            .collect()
    };
    let mut repo = history();
    // b.md at HEAD is 0 1 three 3 4: a line changed, one added, one removed
    repo.file("b.md").data = b"0\n1\nnew\n3\nadded\n".to_vec();
    // A file HEAD hasn't: every line not committed yet
    repo.file("d.md").data = b"x\ny\n".to_vec();
    // As committed: every line HEAD's history's
    repo.file("c.md").data = b"c\n".to_vec();
    let vcs = repo.handle();
    assert_eq!(
        shown(vcs.working_line_origins(&path("b.md")).unwrap()),
        ["four:b.md:1", "base:a.md:1", "-", "base:a.md:3", "-"]
    );
    assert_eq!(
        shown(vcs.working_line_origins(&path("d.md")).unwrap()),
        ["-", "-"]
    );
    assert_eq!(
        shown(vcs.working_line_origins(&path("c.md")).unwrap()),
        ["added:c.md:1"]
    );
    // A file the working copy hasn't, as git refuses it
    assert!(vcs.working_line_origins(&path("gone.md")).is_err());
}

#[test]
fn line_origins_refuse_a_file_not_there_and_a_commit_not_held_and_name_a_submodules_paths() {
    let vcs = history().handle();
    for (at, file, says) in [
        ("base", "b.md", "no such path b.md"),
        ("gone", "a.md", "bad revision 'gone'"),
    ] {
        let refused = vcs.line_origins(&r(at), &path(file)).unwrap_err();
        assert!(refused.to_string().contains(says), "{at} {file}: {refused}");
    }
    let project = FakeRepository {
        submodules: vec![("vendor/lib".to_owned(), Some(history()))],
        ..FakeRepository::default()
    };
    let lib = project.handle().submodule_at("vendor/lib").unwrap();
    assert_eq!(
        origins_row(&*lib, "two", "vendor/lib/a.md"),
        [
            "base:vendor/lib/a.md:1",
            "two:vendor/lib/a.md:2",
            "base:vendor/lib/a.md:3"
        ]
    );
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
    assert_eq!(
        reverse_row(&*lib, "base", "two", "vendor/lib/a.md"),
        [
            "two:vendor/lib/a.md:1 -",
            "base:vendor/lib/a.md:2 two",
            "two:vendor/lib/a.md:3 -"
        ]
    );
}

/// `vcs`'s reverse blame of `file` over `from..to`, as a row: each line of the file at `from` as
/// `commit:path:line deleted_by` (where it last was, and the commit that deleted it, `-` for none)
fn reverse_row(vcs: &dyn VersionControl, from: &str, to: &str, file: &str) -> Vec<String> {
    let name = |commit: &atm_common::ObjectId| {
        (*NAMES.iter().find(|name| id(name) == *commit).unwrap()).to_owned()
    };
    vcs.blame_reverse(&r(from), &r(to), &path(file))
        .unwrap()
        .iter()
        .enumerate()
        .map(|(n, line)| {
            assert_eq!(line.line.0 as usize, n + 1, "numbered from 1, in order");
            let last = &line.last;
            let by = line
                .deleted_by
                .as_ref()
                .map_or_else(|| "-".to_owned(), name);
            format!("{}:{}:{} {by}", name(&last.commit), last.path, last.line.0)
        })
        .collect()
}

#[test]
fn each_line_at_the_start_is_the_last_commit_that_had_it_and_the_one_that_deleted_it() {
    let vcs = history().handle();
    let cases: &[(&str, &str, &str, &[&str])] = &[
        // nothing in the range: every line lasts, where it is
        (
            "base",
            "base",
            "a.md",
            &["base:a.md:1 -", "base:a.md:2 -", "base:a.md:3 -"],
        ),
        // changed right after the start: last at the start, deleted by the next commit
        (
            "base",
            "two",
            "a.md",
            &["two:a.md:1 -", "base:a.md:2 two", "two:a.md:3 -"],
        ),
        (
            "two",
            "three",
            "a.md",
            &["three:a.md:1 -", "two:a.md:2 three", "three:a.md:3 -"],
        ),
        // through a rename and a line put on top: those lasting found at the end, at their new path and line
        (
            "base",
            "four",
            "a.md",
            &["four:b.md:2 -", "base:a.md:2 two", "four:b.md:4 -"],
        ),
    ];
    for (from, to, file, expected) in cases {
        assert_eq!(
            reverse_row(&*vcs, from, to, file),
            *expected,
            "{from}..{to} {file}"
        );
    }
}

#[test]
fn a_file_deleted_in_the_range_has_every_line_deleted_by_that_commit() {
    let mut repo = history();
    repo.commit_on_head("root", "root", &[("c.md", None)]);
    let vcs = repo.handle();
    assert_eq!(
        reverse_row(&*vcs, "added", "root", "c.md"),
        ["added:c.md:1 root"]
    );
    // and an empty file: no lines
    let mut empty = FakeRepository::default();
    empty.commit_on_head("base", "base", &[("e.md", Some(b""))]);
    empty.commit_on_head("two", "two", &[("e.md", None)]);
    assert_eq!(
        reverse_row(&*empty.handle(), "base", "two", "e.md"),
        Vec::<String>::new()
    );
}

#[test]
fn a_reverse_blame_refuses_a_file_not_at_from_an_end_not_held_and_a_from_not_before_to() {
    let vcs = history().handle();
    let cases = [
        ("base", "four", "b.md", "no such path b.md"),
        ("gone", "two", "a.md", "bad revision 'gone'"),
        ("base", "gone", "a.md", "bad revision 'gone'"),
        ("three", "two", "a.md", "isn't in the history of"),
    ];
    for (from, to, file, says) in cases {
        let refused = vcs
            .blame_reverse(&r(from), &r(to), &path(file))
            .unwrap_err();
        assert!(
            refused.to_string().contains(says),
            "{from}..{to} {file}: {refused}"
        );
    }
}

fn range(first: u32, last: u32) -> crate::LineRange {
    crate::LineRange::new(crate::LineNumber(first), crate::LineNumber(last)).unwrap()
}

/// `vcs`'s history of `file`'s lines `first` to `last` over `from..to` (all of it before `to` for an empty `from`),
/// each commit by its name, newest first
fn history_row(
    vcs: &dyn VersionControl,
    (from, to): (&str, &str),
    file: &str,
    (first, last): (u32, u32),
) -> Vec<&'static str> {
    let from = (!from.is_empty()).then(|| r(from));
    vcs.line_history(from.as_ref(), &r(to), &path(file), range(first, last))
        .unwrap()
        .iter()
        .map(|step| name_of(&step.commit))
        .collect()
}

fn name_of(sha: &atm_common::ObjectId) -> &'static str {
    NAMES.iter().find(|name| id(name) == *sha).unwrap()
}

/// Each commit of a line's history with the lines it changed, as its parent had them
#[test]
fn a_lines_history_says_what_each_commit_changed_as_its_parent_had_it() {
    let vcs = history().handle();
    let cases: &[(&str, u32, u32, &[&str])] = &[
        // a line changed twice, then renamed and moved down by a line put on top
        (
            "b.md",
            3,
            3,
            &["three < two:a.md:2-2", "two < base:a.md:2-2", "base"],
        ),
        // the line put on top too: what it was put above, as the parent had it
        (
            "b.md",
            1,
            3,
            &[
                "four < moved:b.md:1-2",
                "three < two:a.md:1-2",
                "two < base:a.md:1-2",
                "base",
            ],
        ),
        // a line added after the first commit: nothing before it
        ("b.md", 5, 5, &["three"]),
    ];
    for (file, first, last, expected) in cases {
        let steps: Vec<String> = vcs
            .line_history(None, &r("four"), &path(file), range(*first, *last))
            .unwrap()
            .iter()
            .map(|step| match &step.before {
                None => name_of(&step.commit).to_owned(),
                Some(b) => format!(
                    "{} < {}:{}:{}-{}",
                    name_of(&step.commit),
                    name_of(&b.commit),
                    b.path,
                    b.lines.first().0,
                    b.lines.last().0
                ),
            })
            .collect();
        assert_eq!(steps, *expected, "{file} {first},{last}");
    }
}

#[test]
fn a_lines_history_is_each_commit_of_the_range_that_changed_them_newest_first() {
    let vcs = history().handle();
    let cases: &[(&str, &str, u32, u32, &[&str])] = &[
        // changed twice: both
        ("three", "a.md", 2, 2, &["three", "two"]),
        // kept since before the range: none
        ("three", "a.md", 1, 1, &[]),
        // added in the range: the commit that added it, and nothing older
        ("three", "a.md", 4, 4, &["three"]),
        // one line added, one kept: the range shrinks to the kept one, which nothing changed
        ("three", "a.md", 3, 4, &["three"]),
        ("three", "a.md", 1, 4, &["three", "two"]),
        // a line put on top: only the range's lines count; through the rename, which changed none
        ("four", "b.md", 1, 1, &["four"]),
        ("four", "b.md", 2, 5, &["three", "two"]),
        ("four", "b.md", 1, 3, &["four", "three", "two"]),
        // a file added in the range
        ("added", "c.md", 1, 1, &["added"]),
    ];
    for (to, file, first, last, expected) in cases {
        assert_eq!(
            history_row(&*vcs, ("base", to), file, (*first, *last)),
            *expected,
            "base..{to} {file} {first},{last}"
        );
    }
    // the range starting later: what came before it isn't in it
    assert_eq!(
        history_row(&*vcs, ("two", "three"), "a.md", (2, 2)),
        ["three"]
    );
    // the range's ends one commit: nothing in it
    assert_eq!(
        history_row(&*vcs, ("four", "four"), "b.md", (1, 5)),
        Vec::<&str>::new()
    );
    // no start: back to the commit that added the lines, through the rename
    assert_eq!(
        history_row(&*vcs, ("", "four"), "b.md", (3, 3)),
        ["three", "two", "base"]
    );
    assert_eq!(history_row(&*vcs, ("", "four"), "b.md", (2, 2)), ["base"]);
    assert_eq!(history_row(&*vcs, ("", "base"), "a.md", (1, 1)), ["base"]);
}

#[test]
fn lines_deleted_from_inside_a_range_count_for_it_and_beside_one_line_dont() {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.md", Some(b"1\n2\n3\n4\n"))]);
    repo.commit_on_head("two", "two", &[("a.md", Some(b"1\n4\n"))]);
    let vcs = repo.handle();
    assert_eq!(history_row(&*vcs, ("base", "two"), "a.md", (1, 2)), ["two"]);
    assert_eq!(
        history_row(&*vcs, ("base", "two"), "a.md", (1, 1)),
        Vec::<&str>::new()
    );
    assert_eq!(
        history_row(&*vcs, ("base", "two"), "a.md", (2, 2)),
        Vec::<&str>::new()
    );
}

#[test]
fn a_lines_history_reaching_the_root_ends_with_it() {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("root", "root", &[("a.md", Some(b"1\n2\n"))]);
    repo.commit_on_head("two", "two", &[("a.md", Some(b"1\ntwo\n"))]);
    repo.commit("elsewhere", &[("x.md", b"x\n")]);
    let vcs = repo.handle();
    assert_eq!(
        history_row(&*vcs, ("elsewhere", "two"), "a.md", (1, 2)),
        ["two", "root"]
    );
}

#[test]
fn a_lines_history_refuses_a_file_not_at_to_lines_past_its_end_and_an_end_not_held() {
    let vcs = history().handle();
    let cases = [
        ("base", "two", "b.md", (1, 1), "There is no path b.md"),
        ("base", "two", "a.md", (3, 4), "has only 3 lines"),
        ("gone", "two", "a.md", (1, 1), "bad revision 'gone'"),
    ];
    for (from, to, file, (first, last), says) in cases {
        let refused = vcs
            .line_history(Some(&r(from)), &r(to), &path(file), range(first, last))
            .unwrap_err();
        assert!(
            refused.to_string().contains(says),
            "{from}..{to} {file}: {refused}"
        );
    }
    // in a submodule, by its path from the project's root
    let project = FakeRepository {
        submodules: vec![("vendor/lib".to_owned(), Some(history()))],
        ..FakeRepository::default()
    };
    let lib = project.handle().submodule_at("vendor/lib").unwrap();
    assert_eq!(
        history_row(&*lib, ("base", "three"), "vendor/lib/a.md", (2, 2)),
        ["three", "two"]
    );
}
