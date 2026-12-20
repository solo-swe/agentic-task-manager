//! Blame read from git's `--line-porcelain`: each line's origin or boundary, the paths it names (quoted ones too), what
//! git's format wouldn't write refused, and what is asked of a scripted git.

use std::sync::Arc;

use atm_fs::git::scripted::ScriptedGit;

use super::*;
use crate::git::test_support::vcs;

const C1: &str = "c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1";
const C2: &str = "c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2";

fn as_is(path: &str) -> String {
    path.to_owned()
}

fn origin(commit: &str, path: &str, line: u32) -> LineOrigin {
    LineOrigin {
        commit: ObjectId::parse(commit).unwrap(),
        path: ProjectPath::parse(path).unwrap(),
        line: LineNumber(line),
    }
}

fn line(number: u32, origin: LineOrigin) -> BlameLine {
    BlameLine {
        line: LineNumber(number),
        origin: Some(origin),
    }
}

fn boundary(number: u32) -> BlameLine {
    BlameLine {
        line: LineNumber(number),
        origin: None,
    }
}

/// What git marks a line's commit with: the boundary, or the commit `previous` names (none: neither)
#[derive(Clone, Copy)]
enum Mark {
    Boundary,
    Previous(&'static str),
    Neither,
}

/// One line's record as `--line-porcelain` writes it, with the headers git adds that atm doesn't read
fn record(commit: &str, at: u32, line: u32, mark: Mark, path: &str, text: &str) -> String {
    let mark = match mark {
        Mark::Boundary => "boundary\n".to_owned(),
        Mark::Previous(sha) => format!("previous {sha} old.md\n"),
        Mark::Neither => String::new(),
    };
    format!(
        "{commit} {at} {line} 1\nauthor t\nauthor-mail <t@example.com>\nauthor-time 1\nauthor-tz +0000\n\
         committer t\ncommitter-mail <t@example.com>\ncommitter-time 1\ncommitter-tz +0000\nsummary a change\n\
         {mark}filename {path}\n\t{text}\n"
    )
}

fn read(porcelain: &str) -> Result<Vec<PorcelainLine>> {
    porcelain_lines(porcelain, &as_is)
}

fn parsed(origin: LineOrigin, line: u32, boundary: bool, previous: Option<&str>) -> PorcelainLine {
    PorcelainLine {
        origin,
        line: LineNumber(line),
        boundary,
        previous: previous.map(|sha| ObjectId::parse(sha).unwrap()),
    }
}

#[test]
fn each_line_has_the_commit_path_and_line_git_places_it_at_its_boundary_mark_and_previous() {
    let porcelain = [
        record(C1, 1, 1, Mark::Boundary, "a.md", "kept from before"),
        record(
            C2,
            4,
            2,
            Mark::Previous(C1),
            "old.md",
            "moved here by a rename",
        ),
        // a line's text can look like a header
        record(C2, 5, 3, Mark::Neither, "a.md", "boundary"),
    ]
    .concat();
    assert_eq!(
        read(&porcelain).unwrap(),
        [
            parsed(origin(C1, "a.md", 1), 1, true, None),
            parsed(origin(C2, "old.md", 4), 2, false, Some(C1)),
            parsed(origin(C2, "a.md", 5), 3, false, None),
        ]
    );
    assert_eq!(read("").unwrap(), [], "an empty file");
    let in_a_submodule = |p: &str| format!("lib/{p}");
    assert_eq!(
        porcelain_lines(
            &record(C2, 1, 1, Mark::Neither, "a.md", "x"),
            &in_a_submodule
        )
        .unwrap(),
        [parsed(origin(C2, "lib/a.md", 1), 1, false, None)],
        "paths shown from the project's root"
    );
}

#[test]
fn what_gits_format_wouldnt_write_is_refused() {
    let cases = [
        ("\tno header\n", "a line with no header"),
        (&format!("{C1} 1 1\n\tno filename\n") as &str, "no filename"),
        ("nonsense 1 1\nfilename a\n\tx\n", "nonsense"),
        (&format!("{C1} one 1\nfilename a\n\tx\n"), "one 1"),
        (&format!("{C1} 1\nfilename a\n\tx\n"), C1),
        (
            &format!("{C1} 1 1\nprevious nonsense a\nfilename a\n\tx\n"),
            "previous nonsense",
        ),
        (&format!("{C1} 1 1\nfilename /abs\n\tx\n"), "/abs"),
        (&format!("{C1} 1 1\nfilename \"open\n\tx\n"), "open"),
    ];
    for (porcelain, says) in cases {
        let refused = read(porcelain).unwrap_err().to_string();
        assert!(refused.contains(says), "{porcelain:?}: {refused}");
    }
}

#[test]
fn a_quoted_path_is_read_with_cs_escapes() {
    let cases = [
        ("plain name.md", "plain name.md"),
        ("\"a\\\"b.md\"", "a\"b.md"),
        ("\"a\\\\b.md\"", "a\\b.md"),
        ("\"tab\\there\"", "tab\there"),
        ("\"\\a\\b\\t\\n\\v\\f\\r\"", "\u{7}\u{8}\t\n\u{b}\u{c}\r"),
        // a byte in octal, and UTF-8 written as its bytes
        ("\"\\001x\"", "\u{1}x"),
        ("\"caf\\303\\251\"", "café"),
        ("\"já\"", "já"),
    ];
    for (written, name) in cases {
        assert_eq!(unquoted(written).unwrap(), name, "{written}");
    }
    for bad in [
        "\"no end",
        "\"\\q\"",
        "\"\\",
        "\"\\7\"",
        "\"\\00\"",
        "\"\\377\"",
        "\"\\400\"",
    ] {
        assert!(unquoted(bad).is_err(), "{bad}");
    }
}

/// What atm asks git for a blame: the porcelain, the user's ignored commits cleared, `options`, then what is blamed
fn asked<'a>(options: &[&'a str], blamed: &'a str, path: &'a str) -> Vec<&'a str> {
    let mut args = vec![
        "-c",
        "core.quotepath=off",
        "blame",
        "--line-porcelain",
        "--ignore-revs-file=",
    ];
    args.extend_from_slice(options);
    args.extend([blamed, "--", path]);
    args
}

fn rev(name: &str) -> Rev {
    Rev::new(name).unwrap()
}

fn path(p: &str) -> ProjectPath {
    ProjectPath::parse(p).unwrap()
}

#[test]
fn a_blame_is_each_line_and_its_origin_in_the_range_a_boundary_line_none() {
    let porcelain = [
        record(C1, 1, 1, Mark::Boundary, "a.md", "older"),
        record(C2, 3, 2, Mark::Previous(C1), "a.md", "changed"),
    ]
    .concat();
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&asked(&[], "base..head", "a.md"), &porcelain)
            .fails(
                &asked(&[], "base..head", "gone.md"),
                128,
                "fatal: no such path gone.md in head",
            ),
    );
    let vcs = vcs(&git);
    assert_eq!(
        vcs.blame(&rev("base"), &rev("head"), &path("a.md"))
            .unwrap(),
        [boundary(1), line(2, origin(C2, "a.md", 3))]
    );
    let refused = vcs
        .blame(&rev("base"), &rev("head"), &path("gone.md"))
        .unwrap_err();
    assert!(refused.to_string().contains("no such path"), "{refused}");
}

fn resolves(commit: &str) -> [&str; 5] {
    [
        "rev-parse",
        "--verify",
        "--quiet",
        "--end-of-options",
        commit,
    ]
}

fn next_after(range: &str) -> [&str; 5] {
    [
        "rev-list",
        "--reverse",
        "--ancestry-path",
        "--end-of-options",
        range,
    ]
}

#[test]
fn a_reverse_blame_is_each_line_at_the_start_its_last_commit_and_what_deleted_it() {
    const END: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";
    const GONE: &str = "dddddddddddddddddddddddddddddddddddddddd";
    // At the start: line 1 changed right after it (the boundary, its child named), 2 and 3 last in C2, whose child
    // deleted the file (git names no next commit: asked once), 4 lasting to the end
    let porcelain = [
        record(C1, 1, 1, Mark::Boundary, "a.md", "one"),
        record(C2, 1, 2, Mark::Neither, "a.md", "two"),
        record(C2, 2, 3, Mark::Neither, "a.md", "three"),
        record(END, 2, 4, Mark::Neither, "b.md", "four"),
    ]
    .concat()
    .replacen("boundary\n", &format!("boundary\nprevious {C2} a.md\n"), 1);
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&resolves("base^{commit}"), &format!("{C1}\n"))
            .answers(&resolves("head^{commit}"), &format!("{END}\n"))
            .answers(&asked(&["--reverse"], "base..head", "a.md"), &porcelain)
            .answers(
                &next_after(&format!("{C2}..head")),
                &format!("{GONE}\n{END}\n"),
            ),
    );
    let fates = vcs(&git)
        .blame_reverse(&rev("base"), &rev("head"), &path("a.md"))
        .unwrap();
    let fate = |line: u32, last: LineOrigin, deleted_by: Option<&str>| ReverseBlameLine {
        line: LineNumber(line),
        last,
        deleted_by: deleted_by.map(|sha| ObjectId::parse(sha).unwrap()),
    };
    assert_eq!(
        fates,
        [
            fate(1, origin(C1, "a.md", 1), Some(C2)),
            fate(2, origin(C2, "a.md", 1), Some(GONE)),
            fate(3, origin(C2, "a.md", 2), Some(GONE)),
            fate(4, origin(END, "b.md", 2), None),
        ]
    );
    let asked_next = git
        .asked_args()
        .iter()
        .filter(|args| args.first().is_some_and(|a| a == "rev-list"))
        .count();
    assert_eq!(asked_next, 1, "once for C2");
}

/// A line not at the end, with no next commit named and none on the way there: git's answer can't be read
#[test]
fn a_reverse_blame_with_no_commit_after_a_lines_last_is_refused() {
    const END: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&resolves("head^{commit}"), &format!("{END}\n"))
            .answers(
                &asked(&["--reverse"], "base..head", "a.md"),
                &record(C2, 1, 1, Mark::Neither, "a.md", "x"),
            )
            .answers(&next_after(&format!("{C2}..head")), ""),
    );
    let refused = vcs(&git)
        .blame_reverse(&rev("base"), &rev("head"), &path("a.md"))
        .unwrap_err();
    assert!(refused.to_string().contains("no commit after"), "{refused}");
    // git failing to list the commits after it: its refusal, as it gave it
    let failing = Arc::new(
        ScriptedGit::new()
            .answers(&resolves("head^{commit}"), &format!("{END}\n"))
            .answers(
                &asked(&["--reverse"], "base..head", "a.md"),
                &record(C2, 1, 1, Mark::Neither, "a.md", "x"),
            )
            .fails(
                &next_after(&format!("{C2}..head")),
                128,
                "fatal: bad object",
            ),
    );
    let refused = vcs(&failing)
        .blame_reverse(&rev("base"), &rev("head"), &path("a.md"))
        .unwrap_err();
    assert!(refused.to_string().contains("bad object"), "{refused}");
}

/// `c..c` has no commit in it: git would blame `HEAD` (forward) or refuse (reverse), so `c` is blamed alone. Forward,
/// every line is a boundary line; reverse, every line lasts, where it is
#[test]
fn a_range_whose_ends_are_one_commit_has_nothing_in_it() {
    let porcelain = [
        record(C1, 1, 1, Mark::Previous(C2), "a.md", "x"),
        record(C2, 2, 2, Mark::Boundary, "a.md", "y"),
    ]
    .concat();
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&resolves("main^{commit}"), &format!("{C1}\n"))
            .answers(&resolves("tip^{commit}"), &format!("{C1}\n"))
            .answers(&asked(&[], "tip", "a.md"), &porcelain),
    );
    let vcs = vcs(&git);
    assert_eq!(
        vcs.blame(&rev("main"), &rev("tip"), &path("a.md")).unwrap(),
        [boundary(1), boundary(2)]
    );
    let fates = vcs
        .blame_reverse(&rev("main"), &rev("tip"), &path("a.md"))
        .unwrap();
    let lasting = |line: u32| ReverseBlameLine {
        line: LineNumber(line),
        last: origin(C1, "a.md", line),
        deleted_by: None,
    };
    assert_eq!(fates, [lasting(1), lasting(2)]);
    assert_eq!(
        git.asked_args().last().unwrap(),
        &asked(&[], "tip", "a.md"),
        "no --reverse for a range with nothing in it"
    );
}

/// A file at one commit, over the whole history: every line has its origin, the root's too, whatever git marks it
#[test]
fn line_origins_are_where_each_line_was_last_changed_the_roots_lines_the_roots() {
    let porcelain = [
        record(C1, 1, 1, Mark::Boundary, "old.md", "from the root"),
        record(C2, 3, 2, Mark::Previous(C1), "a.md", "changed"),
    ]
    .concat();
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&asked(&[], "tip", "a.md"), &porcelain)
            .fails(
                &asked(&[], "tip", "gone.md"),
                128,
                "fatal: no such path gone.md in tip",
            ),
    );
    let vcs = vcs(&git);
    assert_eq!(
        vcs.line_origins(&rev("tip"), &path("a.md")).unwrap(),
        [origin(C1, "old.md", 1), origin(C2, "a.md", 3)]
    );
    let refused = vcs.line_origins(&rev("tip"), &path("gone.md")).unwrap_err();
    assert!(refused.to_string().contains("no such path"), "{refused}");
}

/// ADR-018 §4.7: the working copy blamed with no revision, a line not committed yet git's all-zero commit's, read as
/// none
#[test]
fn the_working_copy_s_lines_are_their_origins_and_none_where_not_committed_yet() {
    const NOT_COMMITTED: &str = "0000000000000000000000000000000000000000";
    let porcelain = [
        record(C1, 1, 1, Mark::Neither, "a.md", "committed"),
        record(NOT_COMMITTED, 2, 2, Mark::Previous(C1), "a.md", "typed now"),
    ]
    .concat();
    let blamed = |path: &'static str| {
        vec![
            "-c",
            "core.quotepath=off",
            "blame",
            "--line-porcelain",
            "--ignore-revs-file=",
            "--",
            path,
        ]
    };
    // HEAD is C2, and has a.md: git blames it
    let in_head = |path: &'static str| {
        vec![
            "ls-tree",
            "-z",
            "--long",
            "--end-of-options",
            C2,
            "--",
            path,
        ]
    };
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&["rev-parse", "--git-dir"], ".git\n")
            .answers(
                &[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    "--end-of-options",
                    "HEAD^{commit}",
                ],
                C2,
            )
            .answers(
                &in_head("a.md"),
                &format!("100644 blob {C1}       9\ta.md\0"),
            )
            .answers(
                &in_head("b.md"),
                &format!("100644 blob {C1}       9\tb.md\0"),
            )
            .answers(&blamed("a.md"), &porcelain)
            .fails(&blamed("b.md"), 128, "fatal: unable to read b.md"),
    );
    let vcs = vcs(&git);
    assert_eq!(
        vcs.working_line_origins(&path("a.md")).unwrap(),
        [Some(origin(C1, "a.md", 1)), None]
    );
    // git's failure is the answer's
    let refused = vcs.working_line_origins(&path("b.md")).unwrap_err();
    assert!(refused.to_string().contains("unable to read"), "{refused}");
}
