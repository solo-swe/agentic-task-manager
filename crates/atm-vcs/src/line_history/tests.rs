//! A line range's bounds, and a line's history asked of a scripted git: what is asked, and what is made of its answer.

use std::sync::Arc;

use atm_fs::git::scripted::ScriptedGit;

use super::*;
use crate::git::test_support::vcs;

const C1: &str = "c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1";
const C2: &str = "c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2";

fn lines(first: u32, last: u32) -> Option<LineRange> {
    LineRange::new(LineNumber(first), LineNumber(last))
}

#[test]
fn a_range_runs_from_its_first_line_to_its_last_never_backwards_never_from_line_0() {
    let one = lines(3, 3).unwrap();
    assert_eq!((one.first(), one.last()), (LineNumber(3), LineNumber(3)));
    let many = lines(1, 9).unwrap();
    assert_eq!((many.first(), many.last()), (LineNumber(1), LineNumber(9)));
    assert_eq!(lines(4, 3), None, "backwards");
    assert_eq!(lines(0, 3), None, "no line 0");
    assert_eq!(lines(0, 0), None);
}

fn asked(traced: &str) -> Vec<&str> {
    vec![
        "-c",
        "core.quotepath=off",
        "log",
        "--format=%H",
        "--no-patch",
        "-L",
        traced,
        "--end-of-options",
        "base..head",
    ]
}

#[test]
fn git_is_asked_the_ranges_log_of_the_lines_and_its_commits_are_the_history_newest_first() {
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&asked("2,4:a.md"), &format!("{C2}\n\n{C1}\n"))
            .answers(&asked("1,1:a.md"), "")
            .answers(&asked("1,1:odd.md"), "not a commit\n")
            .fails(&asked("9,9:a.md"), 128, "fatal: file a.md has only 4 lines"),
    );
    let vcs = vcs(&git);
    let (base, head) = (Rev::new("base").unwrap(), Rev::new("head").unwrap());
    let history = |file: &str, range: LineRange| {
        vcs.line_history(&base, &head, &ProjectPath::parse(file).unwrap(), range)
    };
    assert_eq!(
        history("a.md", lines(2, 4).unwrap()).unwrap(),
        [ObjectId::parse(C2).unwrap(), ObjectId::parse(C1).unwrap()]
    );
    assert_eq!(
        history("a.md", lines(1, 1).unwrap()).unwrap(),
        Vec::<ObjectId>::new()
    );
    let odd = history("odd.md", lines(1, 1).unwrap()).unwrap_err();
    assert!(odd.to_string().contains("not a commit"), "{odd}");
    let past = history("a.md", lines(9, 9).unwrap()).unwrap_err();
    assert!(past.to_string().contains("only 4 lines"), "{past}");
}

/// `c..c`, which git refuses: no commit, `c` asked alone for its refusals
#[test]
fn a_range_whose_ends_are_one_commit_has_no_history_but_its_refusals() {
    let resolves = |commit: &'static str| {
        [
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            commit,
        ]
    };
    let alone = |traced: &'static str| {
        [
            "-c",
            "core.quotepath=off",
            "log",
            "--format=%H",
            "--no-patch",
            "-L",
            traced,
            "--max-count=1",
            "--end-of-options",
            "tip",
        ]
    };
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&resolves("main^{commit}"), &format!("{C1}\n"))
            .answers(&resolves("tip^{commit}"), &format!("{C1}\n"))
            .answers(&alone("1,2:a.md"), &format!("{C2}\n"))
            .fails(&alone("9,9:a.md"), 128, "fatal: file a.md has only 4 lines"),
    );
    let vcs = vcs(&git);
    let (main, tip) = (Rev::new("main").unwrap(), Rev::new("tip").unwrap());
    let a = ProjectPath::parse("a.md").unwrap();
    assert_eq!(
        vcs.line_history(&main, &tip, &a, lines(1, 2).unwrap())
            .unwrap(),
        Vec::<ObjectId>::new()
    );
    assert!(
        vcs.line_history(&main, &tip, &a, lines(9, 9).unwrap())
            .is_err()
    );
}
