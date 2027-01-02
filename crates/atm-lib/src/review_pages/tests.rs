use serde_json::{Value, json};

use super::patches::FileChangeKind;
use super::*;
use crate::reviews::ReviewId;

mod page;
mod view;

fn header(status: Status, author: Option<&str>, reviewers: &[&str]) -> ReviewHeader {
    ReviewHeader {
        id: ReviewId("r".into()),
        reference: ReviewRef("CR-1".into()),
        number: 1,
        title: "T".into(),
        status,
        tasks: Vec::new(),
        author: author.map(Actor::from),
        worker: None,
        reviewers: reviewers.iter().map(|r| Actor::from(*r)).collect(),
        baseline: None,
        created: at("2026-11-17T10:00:00Z"),
        updated: at("2026-11-17T10:00:00Z"),
    }
}

fn at(text: &str) -> atm_common::Instant {
    atm_common::Instant::parse(text).expect("a time")
}

#[test]
fn a_review_fits_the_author_reviewer_and_branch_asked_for() {
    let h = crate::reviews::test_support::model_of(&header(
        Status::Waiting,
        Some("claude:a"),
        &["Ana", "Bo"],
    ));
    let query = |author: Option<&str>, reviewer: Option<&str>, branch: Option<&str>| ReviewQuery {
        author: author.map(String::from),
        reviewer: reviewer.map(String::from),
        branch: branch.map(String::from),
        ..ReviewQuery::default()
    };
    for (q, on, expected) in [
        (query(None, None, None), Some("main"), true),
        (query(Some(""), Some(""), Some("")), None, true),
        (query(Some("claude:a"), None, None), None, true),
        (query(Some("claude:b"), None, None), None, false),
        (query(None, Some("Bo"), None), None, true),
        (query(None, Some("Cy"), None), None, false),
        (query(None, None, Some("dev/1")), Some("dev/1"), true),
        (query(None, None, Some("dev/1")), Some("main"), false),
        (query(None, None, Some("dev/1")), None, false),
        (
            query(Some("claude:a"), Some("Ana"), Some("main")),
            Some("main"),
            true,
        ),
    ] {
        let branch = on.map(|name| atm_common::BranchName::parse(name).unwrap());
        assert_eq!(
            fits(h.data(), branch.as_ref(), &q),
            expected,
            "{q:?} on {on:?}"
        );
    }
    let unknown = crate::reviews::test_support::model_of(&header(Status::Waiting, None, &[]));
    assert!(!fits(
        unknown.data(),
        None,
        &query(Some("claude:a"), None, None)
    ));
    assert!(fits(unknown.data(), None, &query(None, None, None)));
}

#[test]
fn a_status_is_one_of_a_reviews_or_open_every_one_not_decided() {
    assert_eq!(
        status_named("changes_requested").unwrap(),
        [Status::ChangesRequested]
    );
    assert_eq!(status_named("waiting").unwrap(), [Status::Waiting]);
    assert_eq!(status_named("open").unwrap(), Status::OPEN);
    for bad in ["", "Open", "merged"] {
        assert!(matches!(status_named(bad), Err(Error::Invalid(_))), "{bad}");
    }
}

fn review(title: &str, summary: &str, rounds: Vec<Round>) -> Review {
    let mut h = header(Status::Waiting, None, &[]);
    h.title = title.into();
    Review {
        header: h,
        summary: summary.into(),
        chains: Vec::new(),
        rounds,
    }
}

#[test]
fn a_review_mentions_the_query_when_every_word_is_in_its_title_or_summary() {
    let r = review("Fix the Parser", "Handles *empty* input", Vec::new());
    for (q, expected) in [
        ("", true),
        ("parser", true),
        ("PARSER empty", true),
        ("pars inp", true),
        ("parser lexer", false),
        ("missing", false),
    ] {
        assert_eq!(mentions(&r, &words(q)), expected, "{q:?}");
    }
}

#[test]
fn a_status_list_with_one_unknown_status_is_refused_before_anything_is_read() {
    let memory = crate::runtime::MemoryRuntime::of(
        atm_db::MemoryStore::new(Vec::new(), Vec::new(), &serde_json::Map::new()).unwrap(),
    )
    .open("p1");
    let query = ReviewQuery {
        status: vec!["open".into(), "merged".into()],
        ..ReviewQuery::default()
    };
    assert!(matches!(
        list_reviews(&memory, &query),
        Err(Error::Invalid(_))
    ));
    let query = ReviewQuery {
        status: vec!["open".into()],
        ..ReviewQuery::default()
    };
    assert_eq!(list_reviews(&memory, &query).unwrap().reviews.len(), 0);
}

#[test]
fn a_project_in_memory_lists_its_stores_reviews() {
    use crate::reviews::test_support::{AGENT, HAKAN, new_review, project, round, with_status};
    let project = project(
        &json!([
            with_status("T-1", "in_review"),
            with_status("T-2", "in_review")
        ]),
        HAKAN,
    );
    crate::reviews::test_support::open(
        &project,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    );
    crate::reviews::test_support::open(
        &project,
        new_review(&["T-2"], Status::Closed, Some(AGENT)),
        &round(AGENT),
    );
    let listed = |query: ReviewQuery| -> Vec<String> {
        list_reviews(&project, &query)
            .unwrap()
            .reviews
            .into_iter()
            .map(|r| {
                assert_eq!(r.branch, None);
                r.review.reference.0
            })
            .collect()
    };
    assert_eq!(listed(ReviewQuery::default()).len(), 2);
    let open = ReviewQuery {
        status: vec!["open".into()],
        ..ReviewQuery::default()
    };
    assert_eq!(listed(open), ["CR-1"]);
    let of_t2 = ReviewQuery {
        task: Some("T-2".into()),
        ..ReviewQuery::default()
    };
    assert_eq!(listed(of_t2), ["CR-2"]);
    let of_no_task = ReviewQuery {
        task: Some("two words".into()),
        ..ReviewQuery::default()
    };
    assert_eq!(listed(of_no_task), Vec::<String>::new());
    let none = ReviewQuery {
        q: "nothing like it".into(),
        ..ReviewQuery::default()
    };
    assert_eq!(listed(none), Vec::<String>::new());
}

#[test]
fn the_reviews_list_is_served_in_its_order() {
    let list = ReviewList {
        reviews: vec![ListedReview {
            review: header(Status::Waiting, Some("Ana"), &[]),
            branch: None,
            chains: 2,
            open: 1,
            needs_you: true,
            waiting: Some(WaitReason::Review),
            waiting_since: None,
            ended: false,
            listener: Some(crate::review_listen::ReviewListener::Away(
                "claude:1".into(),
            )),
        }],
        unreadable: Vec::new(),
        you: "Bo".into(),
    };
    let served = json!(list);
    let keys = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(keys(&served), ["reviews", "unreadable", "you"]);
    assert_eq!(
        keys(&served["reviews"][0]),
        [
            "review",
            "branch",
            "chains",
            "open",
            "needs_you",
            "waiting",
            "waiting_since",
            "ended",
            "listener"
        ]
    );
    assert_eq!(
        served["reviews"][0]["listener"],
        json!({"kind": "away", "actor": "claude:1"})
    );
}

#[test]
fn the_querys_words_are_every_word_in_any_case() {
    assert_eq!(words("  Two  words "), ["two", "words"]);
    assert_eq!(words(""), Vec::<String>::new());
}

const MODIFIED: &str = "diff --git a/src/a.rs b/src/a.rs\nindex 1..2 100644\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1 +1 @@\n-one\n+two\n";
const ADDED: &str = "diff --git a/new.md b/new.md\nnew file mode 100644\n--- /dev/null\n+++ b/new.md\n@@ -0,0 +1 @@\n+hi\n";
const DELETED: &str = "diff --git a/old.md b/old.md\ndeleted file mode 100644\n--- a/old.md\n+++ /dev/null\n@@ -1 +0,0 @@\n-bye\n";
const RENAMED: &str = "diff --git a/x.txt b/y.txt\nsimilarity index 90%\nrename from x.txt\nrename to y.txt\n@@ -1 +1 @@\n-a\n+b\n";
const MOVED: &str = "diff --git a/p q.txt b/r s.txt\nsimilarity index 100%\nrename from p q.txt\nrename to r s.txt\n";
const BINARY: &str = "diff --git a/img.png b/img.png\nindex 1..2 100644\nBinary files a/img.png and b/img.png differ\n";
const MODE: &str = "diff --git a/run me.sh b/run me.sh\nold mode 100644\nnew mode 100755\n";

#[test]
fn a_patch_is_cut_per_file_each_with_its_paths_and_how_it_changed() {
    let all = [MODIFIED, ADDED, DELETED, RENAMED, MOVED, BINARY, MODE].concat();
    let files = file_patches(&all);
    let summary: Vec<(&str, &str, FileChangeKind, bool)> = files
        .iter()
        .map(|f| (f.old_path.as_str(), f.path.as_str(), f.status, f.binary))
        .collect();
    assert_eq!(
        summary,
        [
            ("src/a.rs", "src/a.rs", FileChangeKind::Modified, false),
            ("new.md", "new.md", FileChangeKind::Added, false),
            ("old.md", "old.md", FileChangeKind::Deleted, false),
            ("x.txt", "y.txt", FileChangeKind::Renamed, false),
            ("p q.txt", "r s.txt", FileChangeKind::Renamed, false),
            ("img.png", "img.png", FileChangeKind::Modified, true),
            ("run me.sh", "run me.sh", FileChangeKind::Modified, false),
        ]
    );
    assert_eq!(files[0].patch, MODIFIED);
    assert_eq!(
        files.iter().map(|f| f.patch.as_str()).collect::<String>(),
        all
    );
}

#[test]
fn a_patchs_counts_are_its_hunks_lines_added_and_removed_never_its_headers() {
    use super::patches::line_counts;
    assert_eq!(line_counts(""), (0, 0));
    assert_eq!(line_counts(RENAMED), (1, 1));
    assert_eq!(line_counts(DELETED), (0, 1));
    assert_eq!(line_counts(BINARY), (0, 0));
    assert_eq!(line_counts(&[ADDED, DELETED].concat()), (1, 1));
    assert_eq!(
        line_counts("--- a/x\n+++ b/x\n@@ -1 +1 @@\n----\n++++\n"),
        (1, 1),
        "a line of +++ or --- in a hunk is content"
    );
    assert_eq!(line_counts(MODE), (0, 0));
}

#[test]
fn a_patchs_fingerprint_is_the_one_the_page_kept_viewed_marks_with() {
    use super::patches::fingerprint;
    for (patch, page) in [
        ("", "811c9dc5"),
        ("a", "e40c292c"),
        ("café 😀\n", "18a7eb01"),
        ("@@ -1 +1 @@\n-a\n+b\n", "2a42dbb4"),
    ] {
        assert_eq!(fingerprint(patch), page, "{patch:?}");
    }
}

fn view_file(path: &str, diff: &str, own: Option<bool>) -> ViewFile {
    ViewFile {
        path: path.into(),
        old_path: path.into(),
        status: FileChangeKind::Modified,
        binary: false,
        submodule: None,
        patch: Some(diff.into()),
        added: 0,
        removed: 0,
        change: String::new(),
        before: None,
        after: None,
        annotated_at: None,
        review_lines: own.map(|in_review| ReviewLines {
            in_review,
            ..ReviewLines::default()
        }),
    }
}

fn kept_paths(view: &ReviewView) -> Vec<&str> {
    view.files
        .iter()
        .filter(|f| f.patch.is_some())
        .map(|f| f.path.as_str())
        .collect()
}

#[test]
fn a_first_answer_keeps_the_reviews_own_patches_in_the_trees_order_within_its_budget() {
    let mut view = ReviewView {
        round: 1,
        against: None,
        now: false,
        files: vec![
            view_file("z.md", "zzzz", Some(true)),
            view_file("src/b.rs", "bbbb", Some(true)),
            view_file("src/a.rs", "aaaa", Some(false)),
            view_file("src/deep/c.rs", "cccc", None),
        ],
    };
    keep_first_patches(&mut view, 8);
    assert_eq!(
        kept_paths(&view),
        ["src/b.rs", "src/deep/c.rs"],
        "a folder's folders first, then its files; another task's file never; the budget reached"
    );
}

#[test]
fn a_first_answer_keeps_its_first_patch_whatever_its_size() {
    let mut view = ReviewView {
        round: 1,
        against: None,
        now: false,
        files: vec![
            view_file("a.md", "a long patch", None),
            view_file("b.md", "b", None),
        ],
    };
    keep_first_patches(&mut view, 4);
    assert_eq!(kept_paths(&view), ["a.md"]);
}

#[test]
fn the_views_kept_are_made_once_each_and_the_oldest_goes_past_four() {
    let views = ReviewViews::default();
    let key = |shown| ViewKey {
        folder: None,
        review: "r".into(),
        rounds: 2,
        shown,
        against: None,
    };
    let calls = std::cell::Cell::new(0);
    let make = |shown| {
        calls.set(calls.get() + 1);
        Ok(ReviewView {
            round: shown,
            against: None,
            now: false,
            files: Vec::new(),
        })
    };
    for shown in [1, 1, 2, 3, 4, 5, 2, 1] {
        assert_eq!(views.view(key(shown), || make(shown)).unwrap().round, shown);
    }
    assert_eq!(
        calls.get(),
        6,
        "1, 2, 3, 4, 5 once each, then 1 again once 5 pushed it out"
    );
    let failed = views.view(key(9), || Err(Error::failed("git failed")));
    assert!(failed.is_err());
    views.view(key(9), || make(9)).unwrap();
    assert_eq!(calls.get(), 7, "a failure is never kept");
}

type Commits<'a> = Option<(Option<&'a str>, Option<&'a str>)>;

#[test]
fn a_submodules_move_is_an_entry_with_its_two_commits() {
    let moved = "diff --git a/lib b/lib\nindex 1111111..2222222 160000\n--- a/lib\n+++ b/lib\n@@ -1 +1 @@\n-Subproject commit 1111111111\n+Subproject commit 2222222222-dirty\n";
    let added = "diff --git a/ext b/ext\nnew file mode 160000\nindex 0000000..3333333\n--- /dev/null\n+++ b/ext\n@@ -0,0 +1 @@\n+Subproject commit 3333333333\n";
    let removed = "diff --git a/old b/old\ndeleted file mode 160000\nindex 4444444..0000000\n--- a/old\n+++ /dev/null\n@@ -1 +0,0 @@\n-Subproject commit 4444444444\n";
    let text = "diff --git a/notes.md b/notes.md\nindex 5..6 100644\n--- a/notes.md\n+++ b/notes.md\n@@ -1 +1 @@\n-Subproject commit 1\n+Subproject commit 2\n";
    let files = file_patches(&[moved, added, removed, text, MODIFIED].concat());
    let entries: Vec<(&str, FileChangeKind, Commits)> = files
        .iter()
        .map(|f| {
            let sub = f
                .submodule
                .as_ref()
                .map(|(a, b)| (a.as_deref(), b.as_deref()));
            (f.path.as_str(), f.status, sub)
        })
        .collect();
    assert_eq!(
        entries,
        [
            (
                "lib",
                FileChangeKind::Modified,
                Some((Some("1111111111"), Some("2222222222")))
            ),
            (
                "ext",
                FileChangeKind::Added,
                Some((None, Some("3333333333")))
            ),
            (
                "old",
                FileChangeKind::Deleted,
                Some((Some("4444444444"), None))
            ),
            ("notes.md", FileChangeKind::Modified, None),
            ("src/a.rs", FileChangeKind::Modified, None),
        ]
    );
}

#[test]
fn a_submodule_moved_without_lines_is_known_by_its_sides_trees() {
    use atm_vcs::fake::{FakeRepository, id};
    let mut repo = FakeRepository::default();
    repo.submodules.push(("crates/lib".into(), None));
    let vcs = repo.handle();
    let renamed = "diff --git a/lib b/crates/lib\nsimilarity index 100%\nrename from lib\nrename to crates/lib\n";
    let empty = "diff --git a/empty.md b/empty.md\nnew file mode 100644\n";
    let patches = file_patches(&[renamed, empty, MODIFIED].concat());
    let (before, after) = (id("before").to_string(), id("after").to_string());
    let linked = super::patches::with_links(&vcs, patches.clone(), Some(&before), &after);
    let subs: Vec<Option<(Option<String>, Option<String>)>> =
        linked.iter().map(|f| f.submodule.clone()).collect();
    assert_eq!(
        subs,
        [Some((None, Some(id("crates/lib").to_string()))), None, None]
    );
    let unlinked = super::patches::with_links(&vcs, patches, None, &"HEAD".to_owned());
    assert!(unlinked.iter().all(|f| f.submodule.is_none()));
}

#[test]
fn an_empty_or_headless_patch_has_no_files() {
    assert_eq!(file_patches(""), []);
    assert_eq!(file_patches("@@ -1 +1 @@\n-a\n+b\n"), []);
    let content = "diff --git a/a.md b/a.md\n--- a/a.md\n+++ b/a.md\n@@ -1 +1 @@\n-+++ b/other\n++++ b/else\n";
    let files = file_patches(content);
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "a.md");
}

#[test]
fn a_header_names_one_path_twice_or_none() {
    assert_eq!(paths_of_header("a/x b/x").as_deref(), Some("x"));
    assert_eq!(paths_of_header("a/a b b/a b").as_deref(), Some("a b"));
    assert_eq!(paths_of_header("a/x b/y"), None);
    assert_eq!(
        paths_of_header("a/xy b/x"),
        None,
        "two paths of different lengths"
    );
    assert_eq!(paths_of_header("a/"), None);
    assert_eq!(paths_of_header(""), None);
}
