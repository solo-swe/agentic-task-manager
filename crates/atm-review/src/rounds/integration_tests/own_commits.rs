use super::super::{
    RangeRound, RoundStart, RoundTrees, RoundView, between, file_changes, from_range, range_moved,
};
use super::code;
use crate::code_review::Resolution;
use crate::folder::convert::{LegacyReview, convert};
use crate::folder::format::ReviewRecord;
use crate::memory::MemoryStore;
use crate::model::{Actor, FileChange, Patch, Review, ReviewRef, Round, RoundKind, Status};
use crate::rules::Reviews;
use crate::test_support::opened;
use atm_common::TASK_DIR;
use atm_vcs::{Rev, Vcs};

struct Repo {
    _dir: atm_common::test_dir::TestDir,
    vcs: Vcs,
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

    fn review(&self, first: (usize, usize)) -> MemoryStore {
        let mut store = MemoryStore::new();
        let first = self.range(first.0, first.1);
        let by = Actor::from("claude:1");
        let review = opened(
            "ATM-1",
            Status::Waiting,
            &["ATM-1"],
            Some(&by),
            Some(first.base.as_str()),
        );
        Reviews::new(&mut store)
            .create(review, &first.round)
            .unwrap();
        store
    }

    fn add(&self, store: &mut MemoryStore, range: (usize, usize)) -> Option<String> {
        let made = self.range(range.0, range.1);
        let model = rounds_of(store);
        let said = range_moved(&self.vcs, code(&model), &made.round, Some(&made.base));
        Reviews::new(store)
            .add_round(&ReviewRef::numbered(1), &made.round)
            .unwrap();
        said
    }

    fn add_own(
        &self,
        store: &mut MemoryStore,
        (base, head): (usize, usize),
        own: &[usize],
        edit: impl FnOnce(&mut OlderRound),
    ) {
        let [only] = own else {
            panic!("one own commit")
        };
        let change = self
            .vcs
            .diff_range(&self.rev(only - 1), &self.rev(*only), &[TASK_DIR])
            .unwrap();
        let mut round = OlderRound {
            files: file_changes(change.files),
            patch: Patch(change.patch),
        };
        edit(&mut round);
        let by = Actor::from("claude:1");
        let mut old = current(store);
        let number = u32::try_from(old.rounds.len()).unwrap() + 1;
        let at = old.header.updated;
        old.rounds.push(Round {
            number,
            kind: RoundKind::Commits {
                base: self.commits[base].clone(),
                head: self.commits[head].clone(),
                commits: own.iter().map(|n| self.commits[*n].clone()).collect(),
            },
            submodule: None,
            files: round.files,
            by: by.clone(),
            at,
            note: None,
        });
        let legacy = LegacyReview {
            diffs: std::collections::BTreeMap::from([(number, round.patch)]),
            resolutions: std::collections::HashMap::new(),
            fallback: Resolution { by, at },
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

struct OlderRound {
    files: Vec<FileChange>,
    patch: Patch,
}

fn current(store: &MemoryStore) -> Review {
    crate::test_support::served(store, &ReviewRef::numbered(1)).unwrap()
}

fn rounds_of(store: &MemoryStore) -> crate::code_review::ReviewModel {
    crate::store::ReviewStore::review(store, &ReviewRef::numbered(1)).unwrap()
}

fn added(patch: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = patch
        .lines()
        .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
        .collect();
    lines.sort_unstable();
    lines
}

fn view_of(repo: &Repo, store: &MemoryStore, since: RoundStart, to: u32) -> RoundView {
    let model = rounds_of(store);
    between(&repo.vcs, &RoundTrees::new(code(&model)), since, to).unwrap()
}

fn view(repo: &Repo, store: &MemoryStore, since: RoundStart, to: u32) -> String {
    view_of(repo, store, since, to).diff.patch
}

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
    let view_files = view_of(&repo, &store, RoundStart::Round(1), 2).diff.files;
    let files: Vec<&str> = view_files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(files, ["a.rs", "b.rs"]);
    assert_eq!(
        added(&view(&repo, &store, RoundStart::Round(1), 2)),
        ["+A2", "+B1"]
    );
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
    assert_eq!(
        added(&view(&repo, &store, RoundStart::Round(2), 3)),
        ["+A3", "+B1", "+B2"]
    );
}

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
    let since = view_of(&repo, &store, RoundStart::Round(1), 2).diff;
    let mut paths: Vec<&str> = since.files.iter().map(|f| f.path.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(paths, ["a.rs", "added.png", "shot.png"]);
}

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
