//! Rounds as a review lives them (ATM-979): a task's rounds added one after the other, by range, by `--file` and from
//! the working copy, each through [`as_increment`] as atm adds it, then read back as a reviewer reads them: each round's
//! files, the view from the base and since the round before, and a comment placed. Interleaved work (other tasks'
//! commits, a merge from the base, a rebase) and binary files. A scenario that finds a problem is `#[ignore]`d with the
//! problem as its reason, until its fix task makes it pass.

use std::collections::HashMap;

use atm_common::{ProjectPath, Result, TaskHandle};
use atm_vcs::fake::{FakeRepository, WorkingCopyFile, id};

use super::super::{
    Placement, RoundDiffs, RoundStart, TaskNames, as_increment, between, from_files, from_range,
    from_working, place, round_tree,
};
use crate::model::{
    Actor, Anchor, Patch, Review, ReviewHeader, ReviewId, ReviewRef, Round, RoundKind, Side, Status,
};
use crate::store::NewRound;

const OWN: &str = "ATM-1";
const OTHER: &str = "ATM-2";
const PNG_ONE: &[u8] = b"PNG\0one";
const PNG_TWO: &[u8] = b"PNG\0two";

/// A review of ATM-1 being lived: the repository, the rounds added so far with their diffs, and what atm said of each.
struct Scenario {
    repo: FakeRepository,
    rounds: Vec<Round>,
    diffs: HashMap<u32, Patch>,
    said: HashMap<u32, Option<String>>,
}

impl RoundDiffs for Scenario {
    fn diff_of(&self, _: &ReviewId, round: u32) -> Result<Patch> {
        self.diffs
            .get(&round)
            .cloned()
            .ok_or_else(|| atm_common::Error::NotFound(format!("no round {round}")))
    }
}

/// A file a commit sets: its path and bytes, none to delete it.
type Change<'a> = (&'a str, Option<&'a [u8]>);

impl Scenario {
    /// A repository whose first commit, `base`, holds `files`.
    fn on(files: &[Change]) -> Self {
        let mut repo = FakeRepository::default();
        repo.commit_on_head("base", "base", files);
        Self {
            repo,
            rounds: Vec::new(),
            diffs: HashMap::new(),
            said: HashMap::new(),
        }
    }

    /// A commit named `name` on `HEAD`.
    fn commit(&mut self, name: &str, message: &str, files: &[Change]) {
        self.repo.commit_on_head(name, message, files);
    }

    /// `HEAD` moved to `name` (a branch switched, or reset before a rebase).
    fn reset(&mut self, name: &str) {
        self.repo.head = Some(id(name));
    }

    /// The working copy made `HEAD`'s files, then `changes` made to it (not committed).
    fn edit(&mut self, changes: &[Change]) {
        let head = self.repo.head.clone().unwrap();
        let mut files = self.repo.commits[&head].files.clone();
        for (path, data) in changes {
            match data {
                Some(data) => files.insert((*path).to_owned(), data.to_vec()),
                None => files.remove(*path),
            };
        }
        self.repo.working = files
            .into_iter()
            .map(|(path, data)| {
                let file = WorkingCopyFile {
                    data,
                    tracked: true,
                    ..WorkingCopyFile::default()
                };
                (path, file)
            })
            .collect();
    }

    fn tasks() -> TaskNames {
        TaskNames {
            own: vec![TaskHandle::parse(OWN).unwrap()],
            others: vec![TaskHandle::parse(OTHER).unwrap()],
        }
    }

    fn review(&self) -> Review {
        Review {
            header: ReviewHeader {
                id: ReviewId("r".into()),
                reference: ReviewRef::numbered(1),
                number: 1,
                title: "T".into(),
                status: Status::Waiting,
                tasks: Vec::new(),
                author: None,
                reviewers: Vec::new(),
                created: atm_common::Instant::EPOCH,
                updated: atm_common::Instant::EPOCH,
            },
            summary: String::new(),
            chains: Vec::new(),
            rounds: self.rounds.clone(),
        }
    }

    /// The round atm records for `new`, as `atm review round` adds it: its increment, numbered after the others.
    fn add(&mut self, new: NewRound) -> u32 {
        let vcs = self.repo.handle();
        let (made, said) = as_increment(&vcs, self, &self.review(), new, &Self::tasks());
        let number = u32::try_from(self.rounds.len()).unwrap() + 1;
        self.diffs.insert(number, made.patch);
        self.said.insert(number, said);
        self.rounds.push(Round {
            number,
            kind: made.kind,
            submodule: made.submodule,
            files: made.files,
            by: made.by,
            at: atm_common::Instant::EPOCH,
        });
        number
    }

    /// `atm review round --range base..head`.
    fn range(&mut self, base: &str, head: &str) -> u32 {
        let new = from_range(&self.repo.handle(), base, head, &by()).unwrap();
        self.add(new)
    }

    /// `atm review round --file …`, of the working copy as it is.
    fn files(&mut self, paths: &[&str]) -> u32 {
        let paths: Vec<ProjectPath> = paths
            .iter()
            .map(|p| ProjectPath::parse(p).unwrap())
            .collect();
        let new = from_files(&self.repo.handle(), &paths, &by()).unwrap();
        self.add(new)
    }

    /// A live review's checkpoint: the working copy against `HEAD`.
    fn working(&mut self) -> u32 {
        let new = from_working(&self.repo.handle(), "HEAD", &by()).unwrap();
        self.add(new)
    }

    /// File `path` as round `n` has it.
    fn text(&self, n: u32, path: &str) -> Option<String> {
        let vcs = self.repo.handle();
        let tree = round_tree(&vcs, self, &self.review(), n).unwrap();
        vcs.file_in(&tree, path)
    }

    /// The files the view of round `n` since `since` shows, each with git's letter for it.
    fn view(&self, since: RoundStart, n: u32) -> Vec<(String, char)> {
        let view = between(&self.repo.handle(), self, &self.review(), since, n).unwrap();
        view.diff
            .files
            .into_iter()
            .map(|f| (f.path, f.status))
            .collect()
    }

    fn kind(&self, n: u32) -> &RoundKind {
        &self.rounds[usize::try_from(n - 1).unwrap()].kind
    }

    fn place(&self, anchor: &Anchor, n: u32) -> Placement {
        place(&self.repo.handle(), self, &self.review(), anchor, n).unwrap()
    }
}

fn by() -> Actor {
    Actor::from("claude:A")
}

fn own(what: &str) -> String {
    format!("feat({OWN}): {what}")
}

fn other(what: &str) -> String {
    format!("feat({OTHER}): {what}")
}

fn shown(files: &[(&str, char)]) -> Vec<(String, char)> {
    files.iter().map(|(p, s)| ((*p).to_owned(), *s)).collect()
}

/// A text file's bytes, as a [`Change`] sets them.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a Change's bytes, none deleting the file"
)]
fn text(s: &str) -> Option<&[u8]> {
    Some(s.as_bytes())
}

fn anchor(round: u32, path: &str, side: Side, line: u32, quote: &str) -> Anchor {
    Anchor {
        round,
        path: Some(path.into()),
        side,
        lines: Some((line, line)),
        quote: Some(quote.into()),
    }
}

// Scenario 1: one task, rounds by range, by --file and mixed

#[test]
fn range_rounds_follow_files_added_changed_deleted_and_changed_back() {
    let mut s = Scenario::on(&[("a.rs", text("1\n2\n3\n")), ("gone.rs", text("g\n"))]);
    s.commit(
        "b",
        &own("first"),
        &[
            ("a.rs", text("one\n2\n3\n")),
            ("new.rs", text("n\n")),
            ("gone.rs", None),
        ],
    );
    let first = s.range("base", "b");
    assert_eq!(
        s.view(RoundStart::Base, first),
        shown(&[("a.rs", 'M'), ("gone.rs", 'D'), ("new.rs", 'A')])
    );
    // a.rs changed back to what the base had
    s.commit("c", &own("back"), &[("a.rs", text("1\n2\n3\n"))]);
    let second = s.range("b", "c");
    assert_eq!(s.text(second, "a.rs").as_deref(), Some("1\n2\n3\n"));
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("a.rs", 'M')])
    );
    // From the base: a.rs is as it was, so only the file added and the one deleted
    assert_eq!(
        s.view(RoundStart::Base, second),
        shown(&[("gone.rs", 'D'), ("new.rs", 'A')])
    );
    // A round with nothing new: an empty increment, the files as they were
    let third = s.range("c", "c");
    assert_eq!(s.view(RoundStart::Round(second), third), shown(&[]));
    assert_eq!(s.text(third, "new.rs").as_deref(), Some("n\n"));
    assert_eq!(s.text(third, "gone.rs"), None);
}

#[test]
fn files_rounds_follow_a_document_through_its_edits() {
    let mut s = Scenario::on(&[("plan.md", text("# Plan\n\nstep 1\n"))]);
    s.edit(&[]);
    let first = s.files(&["plan.md"]);
    assert_eq!(s.view(RoundStart::Base, first), shown(&[("plan.md", 'A')]));
    s.edit(&[("plan.md", text("# Plan\n\nstep 1\nstep 2\n"))]);
    let second = s.files(&["plan.md"]);
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("plan.md", 'M')])
    );
    assert_eq!(
        s.text(second, "plan.md").as_deref(),
        Some("# Plan\n\nstep 1\nstep 2\n")
    );
    // Unchanged since: a round with nothing new
    let third = s.files(&["plan.md"]);
    assert_eq!(s.view(RoundStart::Round(second), third), shown(&[]));
}

#[test]
#[ignore = "a range after a files round shows its files whole, as added: the view since the files round starts from that round's tree, which holds only the files it names"]
fn a_range_then_a_files_round_then_a_range_show_what_each_changed() {
    let mut s = Scenario::on(&[("a.rs", text("1\n2\n3\n"))]);
    s.commit("b", &own("first"), &[("a.rs", text("one\n2\n3\n"))]);
    let first = s.range("base", "b");
    // The design reviewed whole before it is committed
    s.edit(&[("design.md", text("design\n"))]);
    let second = s.files(&["design.md"]);
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("design.md", 'A')])
    );
    // Then committed, with more code
    s.commit(
        "c",
        &own("more"),
        &[
            ("design.md", text("design\n")),
            ("a.rs", text("one\ntwo\n3\n")),
        ],
    );
    let third = s.range("b", "c");
    // Since the files round: the design as it was, so only the code
    assert_eq!(
        s.view(RoundStart::Round(second), third),
        shown(&[("a.rs", 'M')])
    );
    assert_eq!(
        s.view(RoundStart::Base, third),
        shown(&[("a.rs", 'M'), ("design.md", 'A')])
    );
}

// Scenario 2: interleaved work

#[test]
fn other_work_between_rounds_is_left_out_of_the_next() {
    let mut s = Scenario::on(&[("a.rs", text("1\n2\n3\n")), ("b.rs", text("b\n"))]);
    s.commit("mine1", &own("first"), &[("a.rs", text("one\n2\n3\n"))]);
    let first = s.range("base", "mine1");
    s.commit("theirs", &other("theirs"), &[("b.rs", text("B\n"))]);
    s.commit("mine2", &own("second"), &[("a.rs", text("one\ntwo\n3\n"))]);
    let second = s.range("mine1", "mine2");
    assert!(matches!(s.kind(second), RoundKind::Commits { .. }));
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("a.rs", 'M')])
    );
    // Its files: b.rs as the review last saw it
    assert_eq!(s.text(second, "b.rs").as_deref(), Some("b\n"));
    // And a third round after it, from its head, rebuilt on its files
    s.commit(
        "mine3",
        &own("third"),
        &[("a.rs", text("one\ntwo\nthree\n"))],
    );
    let third = s.range("mine2", "mine3");
    assert_eq!(
        s.view(RoundStart::Round(second), third),
        shown(&[("a.rs", 'M')])
    );
    assert_eq!(s.view(RoundStart::Base, third), shown(&[("a.rs", 'M')]));
}

#[test]
fn a_range_from_before_the_last_rounds_end_is_recorded_as_its_increment() {
    let mut s = Scenario::on(&[("a.rs", text("1\n2\n3\n"))]);
    s.commit("b", &own("first"), &[("a.rs", text("one\n2\n3\n"))]);
    let first = s.range("base", "b");
    s.commit("c", &own("second"), &[("a.rs", text("one\ntwo\n3\n"))]);
    // The whole change again, from the base
    let second = s.range("base", "c");
    assert!(
        s.said[&second]
            .as_deref()
            .unwrap()
            .contains("not where round 1 ended")
    );
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("a.rs", 'M')])
    );
    assert_eq!(s.text(second, "a.rs").as_deref(), Some("one\ntwo\n3\n"));
}

#[test]
#[ignore = "other work inside a first round is kept: as_increment has no round before to start from, so round 1 of a range holding another task's commits shows that work"]
fn other_work_inside_the_first_round_is_left_out() {
    let mut s = Scenario::on(&[("a.rs", text("1\n2\n3\n")), ("b.rs", text("b\n"))]);
    s.commit("mine1", &own("first"), &[("a.rs", text("one\n2\n3\n"))]);
    s.commit("theirs", &other("theirs"), &[("b.rs", text("B\n"))]);
    s.commit("mine2", &own("second"), &[("a.rs", text("one\ntwo\n3\n"))]);
    let first = s.range("base", "mine2");
    assert_eq!(s.view(RoundStart::Base, first), shown(&[("a.rs", 'M')]));
}

#[test]
#[ignore = "a merge from the base is the review's own work: its commit names no task, so it is applied, and the round shows everything the base brought in"]
fn a_merge_from_the_base_is_not_the_reviews_work() {
    let mut s = Scenario::on(&[("a.rs", text("1\n2\n3\n")), ("b.rs", text("b\n"))]);
    s.commit("mine1", &own("first"), &[("a.rs", text("one\n2\n3\n"))]);
    let first = s.range("base", "mine1");
    // main gained ATM-2's change to b.rs; merged into the branch (the fake's commits have one parent: the merge commit
    // is what git's diff against its first parent gives)
    s.commit(
        "merge",
        "Merge branch 'main' into dev",
        &[("b.rs", text("B\n"))],
    );
    s.commit("mine2", &own("second"), &[("a.rs", text("one\ntwo\n3\n"))]);
    let second = s.range("mine1", "mine2");
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("a.rs", 'M')])
    );
}

#[test]
#[ignore = "a rebase shows the base's work: the rebased copy of round 1's commit doesn't apply on round 1's files, so the range is kept whole, with the commits the base gained"]
fn a_rebase_keeps_the_round_to_the_reviews_own_change() {
    let mut s = Scenario::on(&[("a.rs", text("1\n2\n3\n")), ("b.rs", text("b\n"))]);
    s.commit("mine1", &own("first"), &[("a.rs", text("one\n2\n3\n"))]);
    let first = s.range("base", "mine1");
    // main gained ATM-2's commit; the branch is rebased on it, and goes on
    s.reset("base");
    s.commit("main", &other("theirs"), &[("b.rs", text("B\n"))]);
    s.commit(
        "mine1-rebased",
        &own("first"),
        &[("a.rs", text("one\n2\n3\n"))],
    );
    s.commit("mine2", &own("second"), &[("a.rs", text("one\ntwo\n3\n"))]);
    let second = s.range("main", "mine2");
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("a.rs", 'M')])
    );
    assert_eq!(s.text(second, "a.rs").as_deref(), Some("one\ntwo\n3\n"));
}

#[test]
#[ignore = "other work in a range after a files round is kept: as_increment leaves a range after a files round as it is, so another task's commits in it are shown"]
fn other_work_in_a_range_after_a_files_round_is_left_out() {
    let mut s = Scenario::on(&[("a.rs", text("1\n2\n3\n")), ("b.rs", text("b\n"))]);
    s.edit(&[("plan.md", text("plan\n"))]);
    let first = s.files(&["plan.md"]);
    s.commit("plan", &own("plan"), &[("plan.md", text("plan\n"))]);
    s.commit("theirs", &other("theirs"), &[("b.rs", text("B\n"))]);
    s.commit("mine", &own("code"), &[("a.rs", text("one\n2\n3\n"))]);
    let second = s.range("base", "mine");
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("a.rs", 'M')])
    );
}

// Scenario 3: binary files

#[test]
fn binary_files_by_range_are_added_changed_and_deleted() {
    let mut s = Scenario::on(&[("a.rs", text("1\n"))]);
    s.commit(
        "add",
        &own("add"),
        &[("logo.png", Some(PNG_ONE)), ("a.rs", text("one\n"))],
    );
    let first = s.range("base", "add");
    assert_eq!(
        s.view(RoundStart::Base, first),
        shown(&[("a.rs", 'M'), ("logo.png", 'A')])
    );
    s.commit("change", &own("change"), &[("logo.png", Some(PNG_TWO))]);
    let second = s.range("add", "change");
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("logo.png", 'M')])
    );
    s.commit("delete", &own("delete"), &[("logo.png", None)]);
    let third = s.range("change", "delete");
    assert_eq!(
        s.view(RoundStart::Round(second), third),
        shown(&[("logo.png", 'D')])
    );
    s.commit("again", &own("again"), &[("logo.png", Some(PNG_ONE))]);
    let fourth = s.range("delete", "again");
    assert_eq!(
        s.view(RoundStart::Round(third), fourth),
        shown(&[("logo.png", 'A')])
    );
    // From the base: the image is as round 1 added it
    assert_eq!(
        s.view(RoundStart::Base, fourth),
        shown(&[("a.rs", 'M'), ("logo.png", 'A')])
    );
}

#[test]
fn binary_files_in_a_round_of_own_commits_come_from_those_commits() {
    let mut s = Scenario::on(&[("a.rs", text("1\n")), ("b.rs", text("b\n"))]);
    s.commit("add", &own("add"), &[("logo.png", Some(PNG_ONE))]);
    let first = s.range("base", "add");
    s.commit("theirs", &other("theirs"), &[("b.rs", text("B\n"))]);
    s.commit(
        "change",
        &own("change"),
        &[("logo.png", Some(PNG_TWO)), ("a.rs", text("one\n"))],
    );
    let second = s.range("add", "change");
    assert!(matches!(s.kind(second), RoundKind::Commits { .. }));
    assert_eq!(
        s.text(second, "logo.png").as_deref(),
        std::str::from_utf8(PNG_TWO).ok()
    );
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("a.rs", 'M'), ("logo.png", 'M')])
    );
    // Deleted by the next, after more other work
    s.commit("theirs2", &other("more"), &[("b.rs", text("BB\n"))]);
    s.commit("delete", &own("delete"), &[("logo.png", None)]);
    let third = s.range("change", "delete");
    assert_eq!(
        s.view(RoundStart::Round(second), third),
        shown(&[("logo.png", 'D')])
    );
}

#[test]
#[ignore = "a files round drops its binary files: its tree is rebuilt from the empty tree and its patch, which doesn't carry them, so an image reviewed by --file isn't in the round at all"]
fn a_files_round_of_an_image_shows_it() {
    let mut s = Scenario::on(&[("a.rs", text("1\n"))]);
    s.edit(&[("shot.png", Some(PNG_ONE))]);
    let first = s.files(&["shot.png"]);
    assert_eq!(s.view(RoundStart::Base, first), shown(&[("shot.png", 'A')]));
    s.edit(&[("shot.png", Some(PNG_TWO))]);
    let second = s.files(&["shot.png"]);
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("shot.png", 'M')])
    );
}

#[test]
#[ignore = "a files round drops its binary files beside its text: the report's text shows, its screenshots don't"]
fn an_image_beside_text_in_a_files_round_shows_both() {
    let mut s = Scenario::on(&[("a.rs", text("1\n"))]);
    s.edit(&[
        ("report.md", text("# Report\n")),
        ("shot.png", Some(PNG_ONE)),
    ]);
    let first = s.files(&["report.md", "shot.png"]);
    assert_eq!(
        s.view(RoundStart::Base, first),
        shown(&[("report.md", 'A'), ("shot.png", 'A')])
    );
    assert_eq!(
        s.text(first, "shot.png").as_deref(),
        std::str::from_utf8(PNG_ONE).ok()
    );
}

#[test]
#[ignore = "a working round drops its binary files: its tree is its base with its patch, binary files left out, so a view since the round before shows an image it didn't touch as deleted"]
fn a_working_round_keeps_its_binary_files() {
    let mut s = Scenario::on(&[("a.rs", text("1\n")), ("logo.png", Some(PNG_ONE))]);
    s.commit("b", &own("first"), &[("a.rs", text("one\n"))]);
    let first = s.range("base", "b");
    // A live review's checkpoint: a.rs edited, the image changed too
    s.edit(&[("a.rs", text("ONE\n")), ("logo.png", Some(PNG_TWO))]);
    let second = s.working();
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("a.rs", 'M'), ("logo.png", 'M')])
    );
}

// What the analysis adds: comments on earlier rounds

#[test]
#[ignore = "a comment on a file a later files round doesn't name drifts: the files round's tree has only its own files, so the file looks gone though it didn't change"]
fn a_comment_on_a_file_a_later_files_round_doesnt_name_stays_where_it_was() {
    let mut s = Scenario::on(&[("a.rs", text("1\n2\n3\n"))]);
    s.commit("b", &own("first"), &[("a.rs", text("one\n2\n3\n"))]);
    let first = s.range("base", "b");
    s.edit(&[("plan.md", text("plan\n"))]);
    let second = s.files(&["plan.md"]);
    let on_a = anchor(first, "a.rs", Side::New, 2, "2");
    assert_eq!(s.place(&on_a, second), Placement::At((2, 2)));
}

#[test]
#[ignore = "an old-side comment is followed as if it were on the new text: place reads the anchor's lines in the round's tree whatever its side, so it lands on a line that doesn't hold its quote"]
fn an_old_side_comment_isnt_placed_on_new_text() {
    let mut s = Scenario::on(&[("a.rs", text("1\n2\n3\n"))]);
    s.commit("b", &own("first"), &[("a.rs", text("one\n2\n3\n"))]);
    let first = s.range("base", "b");
    s.commit("c", &own("second"), &[("a.rs", text("one\n2\nthree\n"))]);
    let second = s.range("b", "c");
    // On the line round 1 removed
    let removed = anchor(first, "a.rs", Side::Old, 1, "1");
    let lines: Vec<String> = s
        .text(second, "a.rs")
        .unwrap()
        .lines()
        .map(String::from)
        .collect();
    match s.place(&removed, second) {
        Placement::At((start, _)) => assert_eq!(
            lines[usize::try_from(start - 1).unwrap()],
            "1",
            "placed on a line without its quote"
        ),
        Placement::Drifted { .. } | Placement::Whole => {}
    }
}

#[test]
fn a_comment_on_an_earlier_round_follows_lines_added_above_it() {
    let mut s = Scenario::on(&[("a.rs", text("1\n2\n3\n"))]);
    s.commit("b", &own("first"), &[("a.rs", text("1\n2\nthree\n"))]);
    let first = s.range("base", "b");
    s.commit("c", &own("second"), &[("a.rs", text("0\n1\n2\nthree\n"))]);
    let second = s.range("b", "c");
    let on_three = anchor(first, "a.rs", Side::New, 3, "three");
    assert_eq!(s.place(&on_three, second), Placement::At((4, 4)));
}
