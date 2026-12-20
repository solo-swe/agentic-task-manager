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

const C0: &str = "c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0";

fn log(traced: &str, max: Option<&'static str>, range: &str) -> Vec<String> {
    let mut args = vec![
        "-c",
        "core.quotepath=off",
        "log",
        "--format=atm-step %H %P",
        "--no-color",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        "-L",
        traced,
    ];
    args.extend(max);
    args.extend(["--end-of-options", range]);
    args.into_iter().map(str::to_owned).collect()
}

fn asked(traced: &str) -> Vec<String> {
    log(traced, None, "base..head")
}

fn strs(args: &[String]) -> Vec<&str> {
    args.iter().map(String::as_str).collect()
}

fn id(sha: &str) -> ObjectId {
    ObjectId::parse(sha).unwrap()
}

fn step(commit: &str, before: Option<(&str, &str, u32, u32)>) -> LineStep {
    LineStep {
        commit: id(commit),
        before: before.map(|(parent, path, first, last)| ParentLines {
            commit: id(parent),
            path: ProjectPath::parse(path).unwrap(),
            lines: lines(first, last).unwrap(),
        }),
    }
}

/// What `git log -L 2,4:a.md` prints: C2 changed lines 2 to 3 of b.md, renamed from a.md; C1 replaced line 2 and put
/// one in (a hunk with no count is of one line); C0 added the file. A removed line that reads like a header is a line
const PRINTED: &str =
    "atm-step c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2 c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1

diff --git a/a.md b/b.md
--- a/a.md
+++ b/b.md
@@ -2,2 +2,3 @@
--- a/not-a-header.md
+two
+three
+four
atm-step c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1 c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0

diff --git a/a.md b/a.md
--- a/a.md
+++ b/a.md
@@ -2 +2,2 @@
-2
+two
+three
@@ -9 +9 @@ a later hunk, of another range, read as nothing
atm-step c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0

diff --git a/a.md b/a.md
--- /dev/null
+++ b/a.md
@@ -0,0 +1,3 @@
+1
+2
+3
";

#[test]
fn git_is_asked_the_ranges_log_of_the_lines_and_each_commit_with_the_lines_it_changed_is_a_step() {
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&strs(&asked("2,4:a.md")), PRINTED)
            .answers(&strs(&asked("1,1:a.md")), "")
            .answers(&strs(&asked("1,1:odd.md")), "not a commit\n")
            .answers(&strs(&asked("1,1:bad.md")), "atm-step nonsense\n")
            .answers(
                &strs(&asked("1,1:hunk.md")),
                &format!("{STEP}{C1} {C0}\n--- a/hunk.md\n@@ -x,y +1 @@\n"),
            )
            .answers(
                &strs(&asked("1,1:pure.md")),
                &format!("{STEP}{C1} {C0}\n--- a/pure.md\n@@ -3,0 +4 @@\n"),
            )
            .fails(
                &strs(&asked("9,9:a.md")),
                128,
                "fatal: file a.md has only 4 lines",
            ),
    );
    let vcs = vcs(&git);
    let (base, head) = (Rev::new("base").unwrap(), Rev::new("head").unwrap());
    let history = |file: &str, range: LineRange| {
        vcs.line_history(
            Some(&base),
            &head,
            &ProjectPath::parse(file).unwrap(),
            range,
        )
    };
    assert_eq!(
        history("a.md", lines(2, 4).unwrap()).unwrap(),
        [
            step(C2, Some((C1, "a.md", 2, 3))),
            step(C1, Some((C0, "a.md", 2, 2))),
            step(C0, None),
        ]
    );
    assert_eq!(history("a.md", lines(1, 1).unwrap()).unwrap(), []);
    // A commit that only put lines in: nothing was there before it
    assert_eq!(
        history("pure.md", lines(1, 1).unwrap()).unwrap(),
        [step(C1, None)]
    );
    for odd in ["odd.md", "bad.md", "hunk.md"] {
        let refused = history(odd, lines(1, 1).unwrap()).unwrap_err();
        assert!(
            refused.to_string().contains("isn't as expected"),
            "{odd}: {refused}"
        );
    }
    let past = history("a.md", lines(9, 9).unwrap()).unwrap_err();
    assert!(past.to_string().contains("only 4 lines"), "{past}");
}

/// A project in a folder of its repository: the parent's path as the project has it
#[test]
fn a_parents_path_is_as_the_project_shows_it() {
    let printed = format!("{STEP}{C1} {C0}\n--- a/a.md\n+++ b/a.md\n@@ -1 +1 @@\n");
    let steps = line_steps(&printed, |inside| format!("lib/{inside}")).unwrap();
    assert_eq!(steps, [step(C1, Some((C0, "lib/a.md", 1, 1)))]);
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
    let alone = |traced: &'static str| log(traced, Some("--max-count=1"), "tip");
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&resolves("main^{commit}"), &format!("{C1}\n"))
            .answers(&resolves("tip^{commit}"), &format!("{C1}\n"))
            .answers(&strs(&alone("1,2:a.md")), &format!("{STEP}{C2}\n"))
            .fails(
                &strs(&alone("9,9:a.md")),
                128,
                "fatal: file a.md has only 4 lines",
            ),
    );
    let vcs = vcs(&git);
    let (main, tip) = (Rev::new("main").unwrap(), Rev::new("tip").unwrap());
    let a = ProjectPath::parse("a.md").unwrap();
    assert_eq!(
        vcs.line_history(Some(&main), &tip, &a, lines(1, 2).unwrap())
            .unwrap(),
        []
    );
    assert!(
        vcs.line_history(Some(&main), &tip, &a, lines(9, 9).unwrap())
            .is_err()
    );
}

/// No start: the end alone, so git follows the lines back to the commit that added them
#[test]
fn a_lines_whole_history_is_asked_of_its_end_alone() {
    let whole = log("3,3:a.md", None, "head");
    let git = Arc::new(
        ScriptedGit::new().answers(&strs(&whole), &format!("{STEP}{C2} {C1}\n{STEP}{C1}\n")),
    );
    let vcs = vcs(&git);
    let head = Rev::new("head").unwrap();
    let a = ProjectPath::parse("a.md").unwrap();
    assert_eq!(
        vcs.line_history(None, &head, &a, lines(3, 3).unwrap())
            .unwrap(),
        [step(C2, None), step(C1, None)]
    );
}
