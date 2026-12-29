use super::super::{
    RangeRound, RoundStart, RoundTrees, RoundView, between, from_range, from_working,
};
use super::code;
use crate::code_review::ReviewModel;
use crate::memory::MemoryStore;
use crate::model::{Actor, ReviewRef, Status};
use crate::rules::Reviews;
use crate::test_support::opened;
use atm_common::TASK_DIR;
use atm_vcs::{Rev, Vcs};

struct Repo {
    dir: atm_common::test_dir::TestDir,
    vcs: Vcs,
    commits: Vec<String>,
}

impl Repo {
    fn new() -> Self {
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
        let steps: [&[(&str, &str)]; 4] = [
            &[
                ("a.rs", "1\n"),
                (".agentic-task-manager/tasks.json", "{}\n"),
            ],
            &[("a.rs", "1\n2\n"), ("b.rs", "b\n")],
            &[
                ("a.rs", "1\n2\n3\n"),
                (".agentic-task-manager/tasks.json", "{\"x\":1}\n"),
            ],
            &[("c.rs", "c\n"), ("b.rs", "b\nb2\n")],
        ];
        let mut commits = Vec::new();
        for (n, files) in steps.iter().enumerate() {
            for (path, text) in *files {
                let path = root.join(path);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, text).unwrap();
            }
            git(&["add", "-A"]);
            git(&["commit", "-q", "-m", &format!("step {n}")]);
            commits.push(git(&["rev-parse", "HEAD"]).trim().to_string());
        }
        let vcs = Vcs::git(&root, atm_fs::git::Git::system());
        Self { dir, vcs, commits }
    }

    fn range(&self, from: usize, to: usize) -> RangeRound {
        let by = Actor::from("claude:1");
        from_range(&self.vcs, &self.commits[from], &self.commits[to], &by).unwrap()
    }

    fn review(&self, ranges: &[(usize, usize)]) -> (MemoryStore, ReviewModel) {
        let mut store = MemoryStore::new();
        let mut reviews = Reviews::new(&mut store);
        let (first, rest) = ranges.split_first().unwrap();
        let first = self.range(first.0, first.1);
        let by = Actor::from("claude:1");
        let review = opened(
            "Rounds",
            Status::Waiting,
            &[],
            Some(&by),
            Some(first.base.as_str()),
        );
        reviews.create(review, &first.round).unwrap();
        for (from, to) in rest {
            reviews
                .add_round(&ReviewRef::numbered(1), &self.range(*from, *to).round)
                .unwrap();
        }
        let review = rounds_of(&store);
        (store, review)
    }

    fn expected(&self, from: usize, to: usize) -> String {
        let (a, b) = (
            Rev::object_id(&self.commits[from]).unwrap(),
            Rev::object_id(&self.commits[to]).unwrap(),
        );
        self.vcs
            .diff_between(&a, &b, &[], &[TASK_DIR])
            .unwrap()
            .patch
    }
}

fn rounds_of(store: &MemoryStore) -> ReviewModel {
    crate::store::ReviewStore::review(store, &ReviewRef::numbered(1)).unwrap()
}

fn view_of(
    repo: &Repo,
    review: &ReviewModel,
    since: RoundStart,
    to: u32,
) -> atm_common::Result<RoundView> {
    between(&repo.vcs, &RoundTrees::new(code(review)), since, to)
}

fn view(repo: &Repo, review: &ReviewModel, since: RoundStart, to: u32) -> String {
    view_of(repo, review, since, to).unwrap().diff.patch
}

#[test]
fn every_view_adds_up_the_increments_whatever_ranges_the_rounds_were_opened_with() {
    let repo = Repo::new();
    let openings: [(&str, [(usize, usize); 3]); 3] = [
        ("cumulative, from the base", [(0, 1), (0, 2), (0, 3)]),
        (
            "incremental, from the round before",
            [(0, 1), (1, 2), (2, 3)],
        ),
        (
            "neither: round 3 from the base, round 2 from round 1",
            [(0, 1), (1, 2), (0, 3)],
        ),
    ];
    for (how, ranges) in openings {
        let (_store, review) = repo.review(&ranges);
        for n in 1..=3u32 {
            let i = usize::try_from(n).unwrap();
            assert_eq!(
                view(&repo, &review, RoundStart::Base, n),
                repo.expected(0, i),
                "{how}: whole({n})"
            );
            for m in 1..n {
                let j = usize::try_from(m).unwrap();
                assert_eq!(
                    view(&repo, &review, RoundStart::Round(m), n),
                    repo.expected(j, i),
                    "{how}: since({m}, {n})"
                );
                let whole_m = view_of(&repo, &review, RoundStart::Base, m).unwrap();
                let since = view_of(&repo, &review, RoundStart::Round(m), n).unwrap();
                let whole_n = view_of(&repo, &review, RoundStart::Base, n).unwrap();
                assert_eq!(
                    whole_m.after, since.before,
                    "{how}: whole({m}) ends where since({m}, {n}) starts"
                );
                assert_eq!(
                    since.after, whole_n.after,
                    "{how}: since({m}, {n}) ends where whole({n}) does"
                );
            }
        }
        assert!(
            !view(&repo, &review, RoundStart::Base, 3).contains(TASK_DIR),
            "{how}"
        );
        assert!(
            view(&repo, &review, RoundStart::Base, 1).contains("+b"),
            "{how}"
        );
    }
}

#[test]
fn a_working_round_after_commits_adds_only_its_own_change_since_the_round_before() {
    let repo = Repo::new();
    let (mut store, _) = repo.review(&[(0, 1), (1, 2)]);
    std::fs::write(repo.dir.path().join("a.rs"), "1\n2\nworking\n").unwrap();
    let working = from_working(&repo.vcs, &repo.commits[1], &Actor::from("claude:1")).unwrap();
    Reviews::new(&mut store)
        .add_round(&ReviewRef::numbered(1), &working)
        .unwrap();
    let review = rounds_of(&store);
    let since = view(&repo, &review, RoundStart::Round(2), 3);
    assert!(
        since.contains("+working") && !since.contains("+2"),
        "{since}"
    );
    let whole = view(&repo, &review, RoundStart::Base, 3);
    assert!(
        whole.contains("+2") && whole.contains("+working") && whole.contains("+b"),
        "{whole}"
    );
}

#[test]
fn a_new_range_round_is_recorded_as_what_it_changed_since_the_round_before() {
    use super::super::range_moved;
    let repo = Repo::new();
    let (_store, model) = repo.review(&[(0, 1), (1, 2)]);
    let review = code(&model);
    let said_of = |review: &crate::code_review::CodeReview, range: &RangeRound| {
        range_moved(&repo.vcs, review, &range.round, Some(&range.base))
    };
    let cumulative = repo.range(0, 3);
    assert_eq!(cumulative.round, repo.range(2, 3).round);
    let said = said_of(review, &cumulative).expect("it says so");
    assert!(
        said.contains("not where round 2 ended") && said.contains(&repo.commits[2][..12]),
        "{said}"
    );
    assert_eq!(said_of(review, &repo.range(2, 3)), None);
    let working = from_working(&repo.vcs, "HEAD", &Actor::from("claude:1")).unwrap();
    assert_eq!(range_moved(&repo.vcs, review, &working, None), None);
    let gone = atm_common::ObjectId::parse(&"b".repeat(40)).unwrap();
    let elsewhere = super::super::tests::code_review(
        super::super::tests::at_object(&atm_common::ObjectId::parse(&"a".repeat(40)).unwrap()),
        vec![super::super::tests::at_object(&gone)],
    );
    assert_eq!(said_of(&elsewhere, &repo.range(0, 3)), None);
}

#[test]
fn a_comment_is_in_the_views_that_hold_its_rounds_increment() {
    use super::super::in_view;
    let cases = [
        (RoundStart::Base, 3, true),
        (RoundStart::Base, 2, true),
        (RoundStart::Base, 1, false),
        (RoundStart::Round(1), 3, true),
        (RoundStart::Round(1), 2, true),
        (RoundStart::Round(2), 3, false),
    ];
    for (since, to, expected) in cases {
        assert_eq!(in_view(since, to, 2), expected, "{since:?} to {to}");
    }
}

#[test]
fn a_view_starts_before_its_round() {
    let repo = Repo::new();
    let (_store, review) = repo.review(&[(0, 1), (1, 2)]);
    for m in [2, 3] {
        assert!(matches!(
            view_of(&repo, &review, RoundStart::Round(m), 2),
            Err(atm_common::Error::Invalid(_))
        ));
    }
    assert!(matches!(
        view_of(&repo, &review, RoundStart::Base, 3),
        Err(atm_common::Error::NotFound(_))
    ));
}
