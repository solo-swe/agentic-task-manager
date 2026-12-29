use super::super::{FakeRepository, id};
use crate::{Rev, VersionControl};

use atm_common::ProjectPath;

fn path(p: &str) -> ProjectPath {
    ProjectPath::parse(p).unwrap()
}

fn r(name: &str) -> Rev {
    Rev::new(name).unwrap()
}

const NAMES: &[&str] = &["base", "two", "three", "moved", "four", "added", "root"];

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
        ("base", "base", "a.md", &["-", "-", "-"]),
        ("base", "two", "a.md", &["-", "two:a.md:2", "-"]),
        (
            "base",
            "three",
            "a.md",
            &["-", "three:a.md:2", "-", "three:a.md:4"],
        ),
        (
            "two",
            "three",
            "a.md",
            &["-", "three:a.md:2", "-", "three:a.md:4"],
        ),
        ("three", "three", "a.md", &["-", "-", "-", "-"]),
        (
            "base",
            "moved",
            "b.md",
            &["-", "three:a.md:2", "-", "three:a.md:4"],
        ),
        (
            "base",
            "four",
            "b.md",
            &["four:b.md:1", "-", "three:a.md:2", "-", "three:a.md:4"],
        ),
        ("base", "added", "c.md", &["added:c.md:1"]),
        ("four", "added", "c.md", &["added:c.md:1"]),
    ];
    for (from, to, file, expected) in cases {
        assert_eq!(row(&*vcs, from, to, file), *expected, "{from}..{to} {file}");
    }
}

#[test]
fn a_range_reaching_the_root_gives_the_roots_lines_to_it() {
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
        (
            "base",
            "a.md",
            &["base:a.md:1", "base:a.md:2", "base:a.md:3"],
        ),
        ("two", "a.md", &["base:a.md:1", "two:a.md:2", "base:a.md:3"]),
        (
            "three",
            "a.md",
            &["base:a.md:1", "three:a.md:2", "base:a.md:3", "three:a.md:4"],
        ),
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
        ("added", "c.md", &["added:c.md:1"]),
    ];
    for (at, file, expected) in cases {
        assert_eq!(origins_row(&*vcs, at, file), *expected, "{at} {file}");
    }
}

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
    repo.file("b.md").data = b"0\n1\nnew\n3\nadded\n".to_vec();
    repo.file("d.md").data = b"x\ny\n".to_vec();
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
        (
            "base",
            "base",
            "a.md",
            &["base:a.md:1 -", "base:a.md:2 -", "base:a.md:3 -"],
        ),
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

#[test]
fn a_lines_history_says_what_each_commit_changed_as_its_parent_had_it() {
    let vcs = history().handle();
    let cases: &[(&str, u32, u32, &[&str])] = &[
        (
            "b.md",
            3,
            3,
            &["three < two:a.md:2-2", "two < base:a.md:2-2", "base"],
        ),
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
        ("three", "a.md", 2, 2, &["three", "two"]),
        ("three", "a.md", 1, 1, &[]),
        ("three", "a.md", 4, 4, &["three"]),
        ("three", "a.md", 3, 4, &["three"]),
        ("three", "a.md", 1, 4, &["three", "two"]),
        ("four", "b.md", 1, 1, &["four"]),
        ("four", "b.md", 2, 5, &["three", "two"]),
        ("four", "b.md", 1, 3, &["four", "three", "two"]),
        ("added", "c.md", 1, 1, &["added"]),
    ];
    for (to, file, first, last, expected) in cases {
        assert_eq!(
            history_row(&*vcs, ("base", to), file, (*first, *last)),
            *expected,
            "base..{to} {file} {first},{last}"
        );
    }
    assert_eq!(
        history_row(&*vcs, ("two", "three"), "a.md", (2, 2)),
        ["three"]
    );
    assert_eq!(
        history_row(&*vcs, ("four", "four"), "b.md", (1, 5)),
        Vec::<&str>::new()
    );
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
