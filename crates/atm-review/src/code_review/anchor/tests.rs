//! ADR-018 §4.4, §4.5 and §11.1: a comment's anchor and where it shows in a later commit, on the fake repository. An
//! anchor or a placement is written as a row: `line commit:path:n`, `live path:n "text"`, `on path:n`, `outdated by
//! commit`, `lost`.

use atm_vcs::MockVersionControl;
use atm_vcs::fake::{FakeRepository, id};

use super::*;

fn commit(name: &str) -> CommitId {
    CommitId::new(id(name))
}

fn path(p: &str) -> ProjectPath {
    ProjectPath::parse(p).unwrap()
}

fn lines(first: u32, last: u32) -> LineRange {
    LineRange::new(LineNumber(first), LineNumber(last)).unwrap()
}

fn shown(at: &str, file: &str) -> FileVersion {
    FileVersion {
        commit: commit(at),
        path: path(file),
    }
}

fn origin(at: &str, file: &str, line: u32) -> LineOrigin {
    LineOrigin {
        commit: id(at),
        path: path(file),
        line: LineNumber(line),
    }
}

const NAMES: &[&str] = &["base", "c1", "c2", "c3", "mv", "del", "amended"];

fn name(sha: &atm_common::ObjectId) -> &'static str {
    NAMES.iter().find(|name| id(name) == *sha).unwrap()
}

fn anchor_row(anchor: &Anchor) -> String {
    match anchor {
        Anchor::Line(o) => format!("line {}:{}:{}", name(&o.commit), o.path, o.line.0),
        Anchor::Live(at) => format!("live {}:{} {:?}", at.path, at.line.0, at.content),
        Anchor::File(file) => format!("file {}:{}", name(file.commit.object()), file.path),
        Anchor::Review => "review".to_owned(),
    }
}

fn placement_row(placement: &Placement) -> String {
    match placement {
        Placement::On { path, line } => format!("on {path}:{}", line.0),
        Placement::Outdated { by } => format!("outdated by {}", name(by.object())),
        Placement::Lost => "lost".to_owned(),
    }
}

/// `base` adds a.md (1 to 5) and x.md; `c1` changes a.md's line 2; `c2` puts a line on top; `c3` changes the line
/// `c1` made; `mv` renames a.md to b.md; `del` deletes x.md. `amended` is a commit on no branch, as a rewrite leaves
/// the commit it replaced
fn history() -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head(
        "base",
        "base",
        &[("a.md", Some(b"1\n2\n3\n4\n5\n")), ("x.md", Some(b"x\n"))],
    );
    repo.commit_on_head("c1", "c1", &[("a.md", Some(b"1\ntwo\n3\n4\n5\n"))]);
    repo.commit_on_head("c2", "c2", &[("a.md", Some(b"0\n1\ntwo\n3\n4\n5\n"))]);
    repo.commit_on_head("c3", "c3", &[("a.md", Some(b"0\n1\nTWO\n3\n4\n5\n"))]);
    repo.commit_on_head(
        "mv",
        "mv",
        &[("a.md", None), ("b.md", Some(b"0\n1\nTWO\n3\n4\n5\n"))],
    );
    repo.commit_on_head("del", "del", &[("x.md", None)]);
    repo.commit("amended", &[("a.md", b"1\ntwo, amended\n3\n4\n5\n")]);
    repo
}

/// A comment made on lines of a file shown at a commit, and the anchor and snippet it gets
struct AnchoredLines {
    at: &'static str,
    file: &'static str,
    lines: (u32, u32),
    anchor: &'static str,
    snippet: &'static str,
}

const fn case(
    at: &'static str,
    file: &'static str,
    lines: (u32, u32),
    anchor: &'static str,
    snippet: &'static str,
) -> AnchoredLines {
    AnchoredLines {
        at,
        file,
        lines,
        anchor,
        snippet,
    }
}

#[test]
fn a_comment_on_lines_is_anchored_to_its_first_lines_blame_origin_with_their_snippet() {
    let vcs = history().handle();
    let cases = [
        // one line, changed in the commit shown
        case("c1", "a.md", (2, 2), "line c1:a.md:2", "two"),
        // the file's first line, older than every round: the commit that added it
        case("c1", "a.md", (1, 1), "line base:a.md:1", "1"),
        // the file's last lines, many
        case("c1", "a.md", (4, 5), "line base:a.md:4", "4\n5"),
        // lines of two commits: the first one's origin, every line in the snippet
        case("c1", "a.md", (1, 3), "line base:a.md:1", "1\ntwo\n3"),
        // the same line shown later, moved down by a line put above it: the same anchor
        case("c2", "a.md", (3, 3), "line c1:a.md:2", "two"),
        // shown in a renamed file: the path the file had where the line was made
        case("mv", "b.md", (2, 2), "line base:a.md:1", "1"),
        case("mv", "b.md", (3, 3), "line c3:a.md:3", "TWO"),
    ];
    for AnchoredLines {
        at,
        file,
        lines: (first, last),
        anchor,
        snippet,
    } in cases
    {
        let (got, kept) = anchor_at(&shown(at, file), lines(first, last), &*vcs).unwrap();
        assert_eq!(anchor_row(&got), anchor, "{at} {file} {first}-{last}");
        assert_eq!(kept.text(), snippet, "{at} {file} {first}-{last}");
    }
}

#[test]
fn a_selection_outside_the_file_or_a_file_not_in_the_commit_is_refused() {
    let vcs = history().handle();
    let cases = [
        (
            "c1",
            "a.md",
            (5, 6),
            "lines 5 to 6 aren't in a.md: it has 5 lines",
        ),
        ("c1", "a.md", (9, 9), "lines 9 to 9 aren't in a.md"),
        ("c1", "b.md", (1, 1), "b.md isn't in"),
        ("del", "x.md", (1, 1), "x.md isn't in"),
    ];
    for (at, file, (first, last), says) in cases {
        let refused = anchor_at(&shown(at, file), lines(first, last), &*vcs).unwrap_err();
        assert!(refused.to_string().contains(says), "{at} {file}: {refused}");
    }
}

#[test]
fn a_blame_version_control_cant_make_or_that_lacks_the_line_is_refused() {
    let mut failing = MockVersionControl::new();
    failing
        .expect_file_in()
        .returning(|_, _| Some("1\n2\n".to_owned()));
    failing
        .expect_line_origins()
        .returning(|_, _| Err(Error::failed("git blame failed")));
    let refused = anchor_at(&shown("c1", "a.md"), lines(1, 1), &failing).unwrap_err();
    assert!(
        refused.to_string().contains("git blame failed"),
        "{refused}"
    );

    let mut short = MockVersionControl::new();
    short
        .expect_file_in()
        .returning(|_, _| Some("1\n2\n".to_owned()));
    short
        .expect_line_origins()
        .returning(|_, _| Ok(vec![origin("base", "a.md", 1)]));
    let refused = anchor_at(&shown("c1", "a.md"), lines(2, 2), &short).unwrap_err();
    assert!(refused.to_string().contains("has no line 2"), "{refused}");
}

#[test]
fn a_comment_on_lines_not_committed_is_anchored_live_to_its_first_line_and_its_text() {
    let working = "one\nnew line\n  indented\nlast";
    let cases: &[((u32, u32), &str, &str)] = &[
        ((2, 2), "live a.md:2 \"new line\"", "new line"),
        (
            (1, 4),
            "live a.md:1 \"one\"",
            "one\nnew line\n  indented\nlast",
        ),
        ((3, 4), "live a.md:3 \"  indented\"", "  indented\nlast"),
    ];
    for ((first, last), anchor, snippet) in cases {
        let (got, kept) = live_anchor_at(&path("a.md"), lines(*first, *last), working).unwrap();
        assert_eq!(anchor_row(&got), *anchor, "{first}-{last}");
        assert_eq!(kept.text(), *snippet, "{first}-{last}");
    }
    let refused = live_anchor_at(&path("a.md"), lines(4, 5), working).unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("aren't in a.md: it has 4 lines"),
        "{refused}"
    );
}

/// C12: a comment on the working copy, as a live review shows it: a line committed already by its origin, as on any
/// commit; one typed since, or in a file never committed, live
#[test]
fn a_comment_on_the_working_copy_is_anchored_by_origin_where_committed_and_live_where_not() {
    let mut repo = history();
    // b.md at HEAD (del) is 0 1 TWO 3 4 5: a line typed after TWO, and 4 changed
    repo.file("b.md").data = b"0\n1\nTWO\ntyped\n3\nfour\n5\n".to_vec();
    repo.file("new.md").data = b"x\ny\n".to_vec();
    let vcs = repo.handle();
    let cases = [
        ("b.md", (3, 3), "line c3:a.md:3", "TWO"),
        ("b.md", (4, 4), "live b.md:4 \"typed\"", "typed"),
        // many lines: the first one's anchor, every line in the snippet
        ("b.md", (4, 5), "live b.md:4 \"typed\"", "typed\n3"),
        ("b.md", (5, 6), "line base:a.md:3", "3\nfour"),
        ("b.md", (6, 6), "live b.md:6 \"four\"", "four"),
        ("new.md", (2, 2), "live new.md:2 \"y\"", "y"),
    ];
    for (file, (first, last), anchor, snippet) in cases {
        let (got, kept) = working_anchor_at(&path(file), lines(first, last), &*vcs).unwrap();
        assert_eq!(anchor_row(&got), anchor, "{file} {first}-{last}");
        assert_eq!(kept.text(), snippet, "{file} {first}-{last}");
    }
    // Lines past the end, and a file the working copy hasn't
    let past = working_anchor_at(&path("new.md"), lines(2, 3), &*vcs).unwrap_err();
    assert!(past.to_string().contains("aren't in new.md"), "{past}");
    assert!(working_anchor_at(&path("gone.md"), lines(1, 1), &*vcs).is_err());
}

#[test]
fn a_working_copy_blame_version_control_cant_make_is_refused() {
    let mut failing = MockVersionControl::new();
    failing
        .expect_read_file()
        .returning(|_| Ok(b"1\n2\n".to_vec()));
    failing
        .expect_working_line_origins()
        .returning(|_| Err(Error::failed("git blame failed")));
    let refused = working_anchor_at(&path("a.md"), lines(1, 1), &failing).unwrap_err();
    assert!(
        refused.to_string().contains("git blame failed"),
        "{refused}"
    );
}

#[test]
fn a_whole_file_or_the_whole_review_is_an_anchor_of_its_own() {
    assert_eq!(
        anchor_row(&Anchor::File(shown("mv", "b.md"))),
        "file mv:b.md"
    );
    assert_eq!(anchor_row(&Anchor::Review), "review");
}

/// Each anchor's file, by the path the anchor names it with; the whole review has none
#[test]
fn an_anchor_points_into_the_file_it_names_and_the_whole_review_into_none() {
    let live = Anchor::Live(LivePosition {
        path: path("new.md"),
        line: LineNumber(2),
        content: "x".into(),
    });
    for (anchor, expected) in [
        (Anchor::Line(origin("c1", "a.md", 3)), Some("a.md")),
        (live, Some("new.md")),
        (Anchor::File(shown("mv", "b.md")), Some("b.md")),
        (Anchor::Review, None),
    ] {
        assert_eq!(
            anchor.path().map(ProjectPath::as_str),
            expected,
            "{anchor:?}"
        );
    }
}

#[test]
fn an_anchored_line_is_found_in_a_later_commit_moved_renamed_or_outdated_by_what_changed_it() {
    let vcs = history().handle();
    let cases: &[(LineOrigin, &str, &str)] = &[
        // in the commit it was made in: on its line
        (origin("c1", "a.md", 2), "c1", "on a.md:2"),
        // a line put above it: moved down
        (origin("c1", "a.md", 2), "c2", "on a.md:3"),
        // a later commit changed it: outdated, naming that commit
        (origin("c1", "a.md", 2), "c3", "outdated by c3"),
        // still outdated after, whatever comes later
        (origin("c1", "a.md", 2), "del", "outdated by c3"),
        // its file renamed: on its line at the new path
        (origin("base", "a.md", 5), "mv", "on b.md:6"),
        (origin("c3", "a.md", 3), "del", "on b.md:3"),
        // its file deleted: outdated by the commit that deleted it
        (origin("base", "x.md", 1), "del", "outdated by del"),
        (origin("base", "x.md", 1), "mv", "on x.md:1"),
        // its commit rewritten (on no branch now) or gone, or not in the commit's history yet: lost
        (origin("amended", "a.md", 2), "del", "lost"),
        (origin("gone", "a.md", 2), "del", "lost"),
        (origin("c3", "a.md", 3), "c1", "lost"),
        // past its file's end, as no blame makes it: lost
        (origin("base", "a.md", 9), "c1", "lost"),
    ];
    for (anchor, head, expected) in cases {
        let got = place(anchor, &commit(head), &*vcs).unwrap();
        assert_eq!(
            placement_row(&got),
            *expected,
            "{}:{}:{} in {head}",
            name(&anchor.commit),
            anchor.path,
            anchor.line.0
        );
    }
}

#[test]
fn one_anchor_is_placed_in_every_round_and_every_span_by_their_end() {
    let vcs = history().handle();
    // The rounds' commits, oldest first, and where c1's comment on line 2 shows at each: a span shows what its end does
    let rounds = ["base", "c1", "c2", "c3", "mv", "del"];
    let expected = [
        "lost",
        "on a.md:2",
        "on a.md:3",
        "outdated by c3",
        "outdated by c3",
        "outdated by c3",
    ];
    let anchor = origin("c1", "a.md", 2);
    for (start, _) in rounds.iter().enumerate() {
        for (end, round) in rounds.iter().enumerate().skip(start) {
            let got = place(&anchor, &commit(round), &*vcs).unwrap();
            assert_eq!(placement_row(&got), expected[end], "span {start}..{end}");
        }
    }
}

#[test]
fn a_history_version_control_cant_read_is_refused() {
    let mut vcs = MockVersionControl::new();
    vcs.expect_resolve()
        .returning(|rev| atm_common::ObjectId::parse(rev.as_str()).ok());
    vcs.expect_is_ancestor()
        .returning(|_, _| Err(Error::failed("git merge-base failed")));
    let refused = place(&origin("c1", "a.md", 2), &commit("c3"), &vcs).unwrap_err();
    assert!(refused.to_string().contains("merge-base"), "{refused}");

    let mut blame = MockVersionControl::new();
    blame
        .expect_resolve()
        .returning(|rev| atm_common::ObjectId::parse(rev.as_str()).ok());
    blame.expect_is_ancestor().returning(|_, _| Ok(true));
    blame
        .expect_blame_reverse()
        .returning(|_, _, _| Err(Error::failed("git blame failed")));
    let refused = place(&origin("c1", "a.md", 2), &commit("c3"), &blame).unwrap_err();
    assert!(
        refused.to_string().contains("git blame failed"),
        "{refused}"
    );
}
