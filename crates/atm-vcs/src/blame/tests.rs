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

/// One line's record as `--line-porcelain` writes it, with the headers git adds that atm doesn't read
fn record(commit: &str, at: u32, line: u32, boundary: bool, path: &str, text: &str) -> String {
    let mark = if boundary {
        "boundary".to_owned()
    } else {
        format!("previous {C1} old.md")
    };
    format!(
        "{commit} {at} {line} 1\nauthor t\nauthor-mail <t@example.com>\nauthor-time 1\nauthor-tz +0000\n\
         committer t\ncommitter-mail <t@example.com>\ncommitter-time 1\ncommitter-tz +0000\nsummary a change\n\
         {mark}\nfilename {path}\n\t{text}\n"
    )
}

#[test]
fn each_line_has_the_commit_path_and_line_it_came_from_and_a_boundary_line_none() {
    let porcelain = [
        record(C1, 1, 1, true, "a.md", "kept from before"),
        record(C2, 4, 2, false, "old.md", "moved here by a rename"),
        // a line's text can look like a header
        record(C2, 5, 3, false, "a.md", "boundary"),
    ]
    .concat();
    assert_eq!(
        blame_lines(&porcelain, &as_is).unwrap(),
        [
            boundary(1),
            line(2, origin(C2, "old.md", 4)),
            line(3, origin(C2, "a.md", 5)),
        ]
    );
    assert_eq!(blame_lines("", &as_is).unwrap(), [], "an empty file");
    let in_a_submodule = |p: &str| format!("lib/{p}");
    assert_eq!(
        blame_lines(&record(C2, 1, 1, false, "a.md", "x"), &in_a_submodule).unwrap(),
        [line(1, origin(C2, "lib/a.md", 1))],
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
        (&format!("{C1} 1 1\nfilename /abs\n\tx\n"), "/abs"),
        (&format!("{C1} 1 1\nfilename \"open\n\tx\n"), "open"),
    ];
    for (porcelain, says) in cases {
        let refused = blame_lines(porcelain, &as_is).unwrap_err().to_string();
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

#[test]
fn git_is_asked_the_ranges_blame_with_the_users_ignored_commits_cleared() {
    let ask = [
        "-c",
        "core.quotepath=off",
        "blame",
        "--line-porcelain",
        "--ignore-revs-file=",
        "base..head",
        "--",
        "a.md",
    ];
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&ask, &record(C2, 1, 1, false, "a.md", "x"))
            .fails(
                &[
                    "-c",
                    "core.quotepath=off",
                    "blame",
                    "--line-porcelain",
                    "--ignore-revs-file=",
                    "base..head",
                    "--",
                    "gone.md",
                ],
                128,
                "fatal: no such path gone.md in head",
            ),
    );
    let vcs = vcs(&git);
    let (base, head) = (Rev::new("base").unwrap(), Rev::new("head").unwrap());
    let path = |p: &str| ProjectPath::parse(p).unwrap();
    assert_eq!(
        vcs.blame(&base, &head, &path("a.md")).unwrap(),
        [line(1, origin(C2, "a.md", 1))]
    );
    let refused = vcs.blame(&base, &head, &path("gone.md")).unwrap_err();
    assert!(refused.to_string().contains("no such path"), "{refused}");
}

/// `c..c` has no commit in it: git would blame `HEAD`, so `c` is blamed alone and every line is a boundary line
#[test]
fn a_range_whose_ends_are_one_commit_has_every_line_a_boundary_line() {
    let resolves = |commit: &'static str| {
        [
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            commit,
        ]
    };
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&resolves("main^{commit}"), &format!("{C1}\n"))
            .answers(&resolves("tip^{commit}"), &format!("{C1}\n"))
            .answers(
                &[
                    "-c",
                    "core.quotepath=off",
                    "blame",
                    "--line-porcelain",
                    "--ignore-revs-file=",
                    "tip",
                    "--",
                    "a.md",
                ],
                &[
                    record(C1, 1, 1, false, "a.md", "x"),
                    record(C2, 2, 2, true, "a.md", "y"),
                ]
                .concat(),
            ),
    );
    let lines = vcs(&git)
        .blame(
            &Rev::new("main").unwrap(),
            &Rev::new("tip").unwrap(),
            &ProjectPath::parse("a.md").unwrap(),
        )
        .unwrap();
    assert_eq!(lines, [boundary(1), boundary(2)]);
}
