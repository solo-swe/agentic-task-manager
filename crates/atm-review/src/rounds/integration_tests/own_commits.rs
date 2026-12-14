//! ATM-786: a review's later rounds are its own commits, whatever else was committed on the branch meanwhile.

use super::super::{RoundStart, TaskNames, as_increment, between, from_range, round_tree};
use crate::memory::MemoryStore;
use crate::model::{Actor, Patch, Review, ReviewRef, RoundKind, Status};
use crate::rules::Reviews;
use crate::store::{NewReview, NewRound, ReviewStore};
use atm_vcs::{Rev, Vcs};

/// A repository made of commits, each a message and the files it writes
struct Repo {
    _dir: atm_common::test_dir::TestDir,
    vcs: Vcs,
    /// Each commit's SHA, in order
    commits: Vec<String>,
}

impl Repo {
    fn new(steps: &[(&str, &[(&str, &str)])]) -> Self {
        let dir = atm_common::test_dir::TestDir::new();
        let root = dir.path().to_path_buf();
        let git = |args: &[&str]| {
            let mut all = vec!["-c", "user.name=t", "-c", "user.email=t@example.com"];
            all.extend_from_slice(args);
            atm_fs::git::Git::system()
                .ask(&all, &root)
                .unwrap_or_else(|| panic!("git {args:?}"))
        };
        git(&["init", "-q"]);
        let mut commits = Vec::new();
        for (message, files) in steps {
            for (path, text) in *files {
                let path = root.join(path);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, text).unwrap();
            }
            git(&["add", "-A"]);
            git(&["commit", "-q", "-m", message]);
            commits.push(git(&["rev-parse", "HEAD"]).trim().to_string());
        }
        let vcs = Vcs::git(&root, atm_fs::git::Git::system());
        Self {
            _dir: dir,
            vcs,
            commits,
        }
    }

    fn range(&self, from: usize, to: usize) -> NewRound {
        from_range(
            &self.vcs,
            &self.commits[from],
            &self.commits[to],
            &Actor::from("claude:1"),
        )
        .unwrap()
    }

    /// A review of task ATM-1 whose first round is `first`
    fn review(&self, first: (usize, usize)) -> MemoryStore {
        let mut store = MemoryStore::new();
        Reviews::new(&mut store)
            .create(NewReview {
                title: "ATM-1".into(),
                summary: String::new(),
                tasks: vec![atm_common::TaskHandle::parse("ATM-1").unwrap()],
                author: Some(Actor::from("claude:1")),
                reviewers: Vec::new(),
                status: Status::Waiting,
                first: self.range(first.0, first.1),
            })
            .unwrap();
        store
    }

    /// The next round of `range`, as the author adds it (atm-lib's `add_round`): recorded by `as_increment` with the
    /// review's own task names and the project's others (ATM-2 and ATM-10), then stored. What it said
    fn add(&self, store: &mut MemoryStore, range: (usize, usize), own: &[&str]) -> Option<String> {
        self.add_as(store, range, own, |_| {})
    }

    /// [`Self::add`], the round changed by `edit` before it is stored (a round as an older atm recorded it)
    fn add_as(
        &self,
        store: &mut MemoryStore,
        range: (usize, usize),
        own: &[&str],
        edit: impl FnOnce(&mut NewRound),
    ) -> Option<String> {
        let review = current(store);
        let names = |list: &[&str]| {
            list.iter()
                .map(|name| atm_common::TaskHandle::parse(name).unwrap())
                .collect::<Vec<_>>()
        };
        let tasks = TaskNames {
            own: names(own),
            others: names(&["ATM-2", "ATM-10"]),
        };
        let (mut round, said) = as_increment(
            &self.vcs,
            store,
            &review,
            self.range(range.0, range.1),
            &tasks,
        );
        edit(&mut round);
        Reviews::new(store)
            .add_round(&ReviewRef::numbered(1), round)
            .unwrap();
        said
    }

    fn short(&self, n: usize) -> String {
        self.commits[n][..12].to_string()
    }
}

fn current(store: &MemoryStore) -> Review {
    store.get_review(&ReviewRef::numbered(1)).unwrap()
}

/// The lines a patch adds, without its `+++` headers
fn added(patch: &str) -> Vec<&str> {
    patch
        .lines()
        .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
        .collect()
}

fn view(repo: &Repo, store: &MemoryStore, since: RoundStart, to: u32) -> String {
    between(&repo.vcs, store, &current(store), since, to)
        .unwrap()
        .diff
        .patch
}

/// Task A (ATM-1) and task B (ATM-2) on one branch: A's first change, B's commit, A's fix, B's again, A's again
fn interleaved() -> Repo {
    Repo::new(&[
        ("base", &[("a.rs", "1\n"), ("b.rs", "x\n")]),
        ("feat(ATM-1): A", &[("a.rs", "1\nA1\n")]),
        ("feat(ATM-2): B", &[("b.rs", "x\nB1\n")]),
        ("fix(ATM-1): A again", &[("a.rs", "1\nA1\nA2\n")]),
        ("feat(ATM-2): B again", &[("b.rs", "x\nB1\nB2\n")]),
        ("fix(ATM-1): A once more", &[("a.rs", "1\nA1\nA2\nA3\n")]),
    ])
}

#[test]
fn a_round_after_another_tasks_commit_is_only_the_reviews_own_commits() {
    let repo = interleaved();
    let mut store = repo.review((0, 1));
    // Round 2 to A's fix, given from the base as agents often do: B's commit between is left out, and said
    let said = repo
        .add(&mut store, (0, 3), &["ATM-1"])
        .expect("it says so");
    assert!(
        said.contains("left out 1 commit(s) of other work") && said.contains(&repo.short(2)),
        "{said}"
    );
    assert!(said.contains("not where round 1 ended"), "{said}");
    let review = current(&store);
    assert_eq!(
        review.rounds[1].kind,
        RoundKind::Commits {
            base: repo.commits[1].clone(),
            head: repo.commits[3].clone(),
            commits: vec![repo.commits[3].clone()],
        }
    );
    // Its files are A's alone; every view of it too
    let files: Vec<&str> = review.rounds[1]
        .files
        .iter()
        .map(|f| f.path.as_str())
        .collect();
    assert_eq!(files, ["a.rs"]);
    assert_eq!(
        added(&view(&repo, &store, RoundStart::Round(1), 2)),
        ["+A2"]
    );
    let whole = view(&repo, &store, RoundStart::Base, 2);
    assert!(
        whole.contains("+A1") && whole.contains("+A2") && !whole.contains("b.rs"),
        "{whole}"
    );
}

#[test]
fn a_round_after_a_round_of_own_commits_is_rebuilt_from_it_too() {
    let repo = interleaved();
    let mut store = repo.review((0, 1));
    repo.add(&mut store, (1, 3), &["ATM-1"]);
    // Round 3, from where round 2 ended: B's second commit is left out, and B's first stays out though head has it
    repo.add(&mut store, (3, 5), &["ATM-1"]);
    let whole = view(&repo, &store, RoundStart::Base, 3);
    assert!(
        whole.contains("+A3") && whole.contains("+A2") && !whole.contains("b.rs"),
        "{whole}"
    );
    assert_eq!(
        added(&view(&repo, &store, RoundStart::Round(2), 3)),
        ["+A3"]
    );
}

#[test]
fn a_round_of_only_own_commits_after_a_rebuilt_one_is_rebuilt_too() {
    let repo = Repo::new(&[
        ("base", &[("a.rs", "1\n"), ("b.rs", "x\n")]),
        ("feat(ATM-1): A", &[("a.rs", "1\nA1\n")]),
        ("feat(ATM-2): B", &[("b.rs", "x\nB1\n")]),
        ("fix(ATM-1): A again", &[("a.rs", "1\nA1\nA2\n")]),
        ("fix(ATM-1): A once more", &[("a.rs", "1\nA1\nA2\nA3\n")]),
    ]);
    let mut store = repo.review((0, 1));
    repo.add(&mut store, (1, 3), &["ATM-1"]);
    // Nothing of other work in round 3's range, but its head's files have B's commit: still rebuilt, saying so
    let said = repo
        .add(&mut store, (3, 4), &["ATM-1"])
        .expect("it says so");
    assert!(said.contains("only the review's own commits"), "{said}");
    assert!(matches!(
        current(&store).rounds[2].kind,
        RoundKind::Commits { .. }
    ));
    let whole = view(&repo, &store, RoundStart::Base, 3);
    assert!(whole.contains("+A3") && !whole.contains("b.rs"), "{whole}");
}

#[test]
fn a_range_of_only_the_reviews_commits_is_a_plain_range_as_before() {
    let repo = Repo::new(&[
        ("base", &[("a.rs", "1\n")]),
        ("feat(ATM-1): A", &[("a.rs", "1\nA1\n")]),
        ("fix(ATM-1): A again", &[("a.rs", "1\nA1\nA2\n")]),
    ]);
    let mut store = repo.review((0, 1));
    assert_eq!(repo.add(&mut store, (1, 2), &["ATM-1"]), None);
    assert_eq!(
        current(&store).rounds[1].kind,
        RoundKind::Range {
            base: repo.commits[1].clone(),
            head: repo.commits[2].clone(),
        }
    );
}

#[test]
fn a_review_without_tasks_keeps_its_range_whole() {
    let repo = interleaved();
    let mut store = repo.review((0, 1));
    assert_eq!(repo.add(&mut store, (1, 3), &[]), None);
    assert!(matches!(
        current(&store).rounds[1].kind,
        RoundKind::Range { .. }
    ));
    assert!(view(&repo, &store, RoundStart::Round(1), 2).contains("+B1"));
}

#[test]
fn a_commit_is_the_reviews_by_its_task_named_as_a_whole_word_key_or_id() {
    let repo = Repo::new(&[
        ("base", &[("a.rs", "1\n"), ("b.rs", "x\n"), ("c.rs", "y\n")]),
        ("feat(ATM-1): A", &[("a.rs", "1\nA1\n")]),
        // Another task whose key starts with A's: not A's
        ("feat(ATM-10): another", &[("b.rs", "x\nB\n")]),
        // A's by its ID, as a commit template with {uuid} names it, though it names another task too
        (
            "chore(ATM-2): 01a21f69-b557-74aa-b619-99b5ca3e3403 tidied",
            &[("c.rs", "y\nC\n")],
        ),
    ]);
    let mut store = repo.review((0, 1));
    repo.add(
        &mut store,
        (1, 3),
        &["ATM-1", "01a21f69-b557-74aa-b619-99b5ca3e3403"],
    );
    let RoundKind::Commits { commits, .. } = &current(&store).rounds[1].kind else {
        panic!("a round of own commits");
    };
    assert_eq!(commits, &[repo.commits[3].clone()]);
    let since = view(&repo, &store, RoundStart::Round(1), 2);
    assert!(since.contains("+C") && !since.contains("+B"), "{since}");
}

/// A commit naming no task (a plain `git commit`) can't be told apart: it is kept, and left out is only what names
/// another task
#[test]
fn a_commit_naming_no_task_is_kept_with_the_reviews() {
    let repo = Repo::new(&[
        ("base", &[("a.rs", "1\n"), ("b.rs", "x\n"), ("c.rs", "y\n")]),
        ("feat(ATM-1): A", &[("a.rs", "1\nA1\n")]),
        ("the fix", &[("c.rs", "y\nfixed\n")]),
        ("feat(ATM-2): B", &[("b.rs", "x\nB1\n")]),
    ]);
    let mut store = repo.review((0, 1));
    repo.add(&mut store, (1, 3), &["ATM-1"]);
    assert_eq!(
        added(&view(&repo, &store, RoundStart::Round(1), 2)),
        ["+fixed"]
    );
    // With no other work in its range, it is a plain range, as before
    let only = Repo::new(&[
        ("base", &[("a.rs", "1\n")]),
        ("feat(ATM-1): A", &[("a.rs", "1\nA1\n")]),
        ("the fix", &[("a.rs", "1\nA1\nfixed\n")]),
    ]);
    let mut store = only.review((0, 1));
    assert_eq!(only.add(&mut store, (1, 2), &["ATM-1"]), None);
    assert!(matches!(
        current(&store).rounds[1].kind,
        RoundKind::Range { .. }
    ));
}

#[test]
fn own_commits_that_need_the_other_work_keep_the_range_whole_saying_so() {
    let repo = Repo::new(&[
        ("base", &[("a.rs", "1\n")]),
        ("feat(ATM-1): A", &[("a.rs", "1\nA1\n")]),
        ("feat(ATM-2): B", &[("a.rs", "1\nA1\nB1\n")]),
        // A's fix changes B's line: it doesn't apply without B's commit
        ("fix(ATM-1): A on B", &[("a.rs", "1\nA1\nB1 and A\n")]),
    ]);
    let mut store = repo.review((0, 1));
    let said = repo
        .add(&mut store, (1, 3), &["ATM-1"])
        .expect("it says so");
    assert!(
        said.contains("don't apply without the other work") && said.contains(&repo.short(2)),
        "{said}"
    );
    assert!(matches!(
        current(&store).rounds[1].kind,
        RoundKind::Range { .. }
    ));
}

/// ATM-1027: A's report and its screenshots after B's commit, which adds a picture of its own
fn with_screenshots() -> Repo {
    Repo::new(&[
        (
            "base",
            &[("a.rs", "1\n"), ("b.rs", "x\n"), ("shot.png", "PNG\0old")],
        ),
        ("feat(ATM-1): A", &[("a.rs", "1\nA1\n")]),
        (
            "feat(ATM-2): B",
            &[("b.rs", "x\nB1\n"), ("other.png", "PNG\0B")],
        ),
        (
            "test(ATM-1): A's report",
            &[
                ("a.rs", "1\nA1\nA2\n"),
                ("shot.png", "PNG\0new"),
                ("added.png", "PNG\0added"),
            ],
        ),
    ])
}

/// What round `number`'s tree has at `path`
fn in_round(repo: &Repo, store: &MemoryStore, number: u32, path: &str) -> Option<String> {
    let tree = round_tree(&repo.vcs, store, &current(store), number).unwrap();
    repo.vcs.file_in(&tree, path)
}

#[test]
fn a_round_of_own_commits_carries_the_binary_files_they_change() {
    let repo = with_screenshots();
    let mut store = repo.review((0, 1));
    repo.add(&mut store, (1, 3), &["ATM-1"]);
    let review = current(&store);
    assert!(matches!(review.rounds[1].kind, RoundKind::Commits { .. }));
    // Listed, as binary; B's picture not
    let mut binary: Vec<&str> = review.rounds[1]
        .files
        .iter()
        .filter(|f| f.binary)
        .map(|f| f.path.as_str())
        .collect();
    binary.sort_unstable();
    assert_eq!(binary, ["added.png", "shot.png"]);
    // In its tree as the commit has them, which is what the report's images are served from
    assert_eq!(
        in_round(&repo, &store, 2, "added.png").as_deref(),
        Some("PNG\0added")
    );
    assert_eq!(
        in_round(&repo, &store, 2, "shot.png").as_deref(),
        Some("PNG\0new")
    );
    assert_eq!(in_round(&repo, &store, 2, "other.png"), None);
    assert_eq!(
        in_round(&repo, &store, 1, "shot.png").as_deref(),
        Some("PNG\0old")
    );
    // And in the view since round 1
    let since = between(&repo.vcs, &store, &current(&store), RoundStart::Round(1), 2)
        .unwrap()
        .diff;
    let mut paths: Vec<&str> = since.files.iter().map(|f| f.path.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(paths, ["a.rs", "added.png", "shot.png"]);
}

/// A round an older atm recorded lists no binary file and its patch has none: its tree takes them from its commits
#[test]
fn a_round_of_own_commits_recorded_without_its_binary_files_still_has_them() {
    let repo = with_screenshots();
    let mut store = repo.review((0, 1));
    let commit = |n: usize| Rev::object_id(&repo.commits[n]).unwrap();
    let (from, to) = (commit(1), commit(3));
    let text = repo
        .vcs
        .diff_between(&from, &to, &["a.rs".to_string()], &[])
        .unwrap()
        .patch;
    repo.add_as(&mut store, (1, 3), &["ATM-1"], |round| {
        round.files.retain(|f| !f.binary);
        round.patch = Patch(text);
    });
    assert!(current(&store).rounds[1].files.iter().all(|f| !f.binary));
    assert_eq!(
        in_round(&repo, &store, 2, "added.png").as_deref(),
        Some("PNG\0added")
    );
    assert_eq!(
        in_round(&repo, &store, 2, "shot.png").as_deref(),
        Some("PNG\0new")
    );
    assert_eq!(
        in_round(&repo, &store, 2, "a.rs").as_deref(),
        Some("1\nA1\nA2\n")
    );
}
