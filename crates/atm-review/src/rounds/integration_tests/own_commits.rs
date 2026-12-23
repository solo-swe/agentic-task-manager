//! A review's later rounds on a branch other tasks commit to meanwhile, in git: a new round is every commit of its
//! range, another task's too (ADR-018 §2: attribution shows those lines as that task's, §4.3), and a round of own
//! commits an older atm recorded (ATM-786) is read as it is, its binary files from its commits (ATM-1027).

use super::super::{
    RangeRound, RoundStart, RoundTrees, RoundView, as_increment, between, file_changes, from_range,
};
use super::code;
use crate::code_review::Resolution;
use crate::folder::convert::{LegacyReview, convert};
use crate::folder::format::ReviewRecord;
use crate::memory::MemoryStore;
use crate::model::{Actor, Patch, Review, ReviewRef, Round, RoundKind, Status};
use crate::rules::Reviews;
use crate::store::{NewReview, NewRound};
use atm_common::TASK_DIR;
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

    fn range(&self, from: usize, to: usize) -> RangeRound {
        from_range(
            &self.vcs,
            &self.commits[from],
            &self.commits[to],
            &Actor::from("claude:1"),
        )
        .unwrap()
    }

    fn rev(&self, n: usize) -> Rev {
        Rev::object_id(&self.commits[n]).unwrap()
    }

    /// A review of task ATM-1 whose first round is `first`
    fn review(&self, first: (usize, usize)) -> MemoryStore {
        let mut store = MemoryStore::new();
        let first = self.range(first.0, first.1);
        Reviews::new(&mut store)
            .create(&NewReview {
                title: "ATM-1".into(),
                summary: String::new(),
                tasks: vec![atm_common::TaskHandle::parse("ATM-1").unwrap()],
                author: Some(Actor::from("claude:1")),
                reviewers: Vec::new(),
                baseline: Some(first.base),
                status: Status::Waiting,
                first: first.round,
            })
            .unwrap();
        store
    }

    /// The next round of `range`, as the author adds it (atm-lib's `add_round`): recorded by `as_increment`, then
    /// stored. What it said
    fn add(&self, store: &mut MemoryStore, range: (usize, usize)) -> Option<String> {
        let made = self.range(range.0, range.1);
        let model = rounds_of(store);
        let (round, said) = as_increment(&self.vcs, code(&model), made.round, Some(&made.base));
        Reviews::new(store)
            .add_round(&ReviewRef::numbered(1), &round)
            .unwrap();
        said
    }

    /// A round of own commits as an older atm recorded it (ATM-786): from commit `base` to `head`, of `own`, whose
    /// patch is `own` applied on the round before's files, here each commit's change from its parent (no other work
    /// under them), after `edit`; then the review as `atm db migrate` converts it, which `store` holds from now
    fn add_own(
        &self,
        store: &mut MemoryStore,
        (base, head): (usize, usize),
        own: &[usize],
        edit: impl FnOnce(&mut NewRound),
    ) {
        let [only] = own else {
            panic!("one own commit")
        };
        let change = self
            .vcs
            .diff_range(&self.rev(only - 1), &self.rev(*only), &[TASK_DIR])
            .unwrap();
        let mut round = NewRound {
            kind: RoundKind::Commits {
                base: self.commits[base].clone(),
                head: self.commits[head].clone(),
                commits: own.iter().map(|n| self.commits[*n].clone()).collect(),
            },
            submodule: None,
            files: file_changes(change.files),
            patch: Patch(change.patch),
            by: Actor::from("claude:1"),
            note: None,
        };
        edit(&mut round);
        let mut old = current(store);
        let number = u32::try_from(old.rounds.len()).unwrap() + 1;
        let at = old.header.updated;
        old.rounds.push(Round {
            number,
            kind: round.kind,
            submodule: None,
            files: round.files,
            by: round.by.clone(),
            at,
            note: None,
        });
        let legacy = LegacyReview {
            diffs: std::collections::BTreeMap::from([(number, round.patch)]),
            resolutions: std::collections::HashMap::new(),
            fallback: Resolution { by: round.by, at },
            review: old,
        };
        let converted = convert(&legacy, &*self.vcs).unwrap();
        *store = MemoryStore::new().holding(ReviewRecord {
            review: converted,
            unread: Vec::new(),
        });
    }

    fn short(&self, n: usize) -> String {
        self.commits[n][..12].to_string()
    }
}

fn current(store: &MemoryStore) -> Review {
    crate::test_support::served(store, &ReviewRef::numbered(1)).unwrap()
}

/// CR-1's rounds, as `store` holds them
fn rounds_of(store: &MemoryStore) -> crate::code_review::ReviewModel {
    crate::store::ReviewStore::review(store, &ReviewRef::numbered(1)).unwrap()
}

/// The lines a patch adds, without its `+++` headers
fn added(patch: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = patch
        .lines()
        .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
        .collect();
    lines.sort_unstable();
    lines
}

/// The view of round `to` since `since` of the review `store` holds.
fn view_of(repo: &Repo, store: &MemoryStore, since: RoundStart, to: u32) -> RoundView {
    let model = rounds_of(store);
    between(&repo.vcs, &RoundTrees::new(code(&model)), since, to).unwrap()
}

fn view(repo: &Repo, store: &MemoryStore, since: RoundStart, to: u32) -> String {
    view_of(repo, store, since, to).diff.patch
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
fn a_round_after_another_tasks_commit_holds_every_commit_from_where_the_round_before_ended() {
    let repo = interleaved();
    let mut store = repo.review((0, 1));
    // Round 2 to A's fix, given from the base as agents often do: from where round 1 ended, said
    let said = repo.add(&mut store, (0, 3)).expect("it says so");
    assert!(said.contains("not where round 1 ended"), "{said}");
    assert!(said.contains(&repo.short(1)), "{said}");
    let review = current(&store);
    assert_eq!(
        review.rounds[1].kind,
        RoundKind::Commit {
            commit: repo.commits[3].clone(),
            version: super::super::COMMIT_ROUND_FORMAT,
        }
    );
    // B's commit is in it: its file in the view (a commit round's files are derived, never listed), and its line
    let view_files = view_of(&repo, &store, RoundStart::Round(1), 2).diff.files;
    let files: Vec<&str> = view_files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(files, ["a.rs", "b.rs"]);
    assert_eq!(
        added(&view(&repo, &store, RoundStart::Round(1), 2)),
        ["+A2", "+B1"]
    );
    // Round 3 from round 2's commit; the whole review from round 1's base
    assert_eq!(repo.add(&mut store, (3, 5)), None);
    assert_eq!(
        added(&view(&repo, &store, RoundStart::Round(2), 3)),
        ["+A3", "+B2"]
    );
    let whole = view(&repo, &store, RoundStart::Base, 3);
    assert_eq!(added(&whole), ["+A1", "+A2", "+A3", "+B1", "+B2"]);
}

#[test]
fn a_round_after_an_older_atms_round_of_own_commits_starts_at_its_head() {
    let repo = interleaved();
    let mut store = repo.review((0, 1));
    repo.add_own(&mut store, (1, 3), &[3], |_| {});
    assert_eq!(repo.add(&mut store, (3, 5)), None);
    // Round 2's tree was rebuilt without B's first commit; round 3's is its commit's, which has it
    assert_eq!(
        added(&view(&repo, &store, RoundStart::Round(2), 3)),
        ["+A3", "+B1", "+B2"]
    );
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
    let model = rounds_of(store);
    let tree = RoundTrees::new(code(&model))
        .tree(&repo.vcs, number)
        .unwrap();
    repo.vcs.file_in(&tree, path)
}

#[test]
fn a_round_of_own_commits_carries_the_binary_files_they_change() {
    let repo = with_screenshots();
    let mut store = repo.review((0, 1));
    repo.add_own(&mut store, (1, 3), &[3], |_| {});
    // In its tree as the commit has them, which is what the report's images are served from; B's picture not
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
    let since = view_of(&repo, &store, RoundStart::Round(1), 2).diff;
    let mut paths: Vec<&str> = since.files.iter().map(|f| f.path.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(paths, ["a.rs", "added.png", "shot.png"]);
}

/// A round an older atm recorded lists no binary file and its patch has none: its tree takes them from its commits
#[test]
fn a_round_of_own_commits_recorded_without_its_binary_files_still_has_them() {
    let repo = with_screenshots();
    let mut store = repo.review((0, 1));
    let text = repo
        .vcs
        .diff_between(&repo.rev(1), &repo.rev(3), &["a.rs".to_string()], &[])
        .unwrap()
        .patch;
    repo.add_own(&mut store, (1, 3), &[3], |round| {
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
