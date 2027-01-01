use std::collections::HashMap;

use atm_common::{ObjectId, ProjectPath};
use atm_vcs::fake::{FakeRepository, WorkingCopyFile, id};

use super::super::{
    Placement, RoundStart, RoundTrees, between, from_files, from_range, from_working, place,
    range_moved,
};
use super::{at_object, chain_place, code_review, read_back, stored};
use crate::code_review::{
    ChainPlace, CodeReview, CodeVersion, Increment, Markdown, Round, RoundContent,
};
use crate::model::{Actor, Patch};

const OWN: &str = "ATM-1";
const OTHER: &str = "ATM-2";
const PNG_ONE: &[u8] = b"PNG\0one";
const PNG_TWO: &[u8] = b"PNG\0two";

struct Scenario {
    repo: FakeRepository,
    review: Option<CodeReview>,
    said: HashMap<u32, Option<String>>,
}

type Change<'a> = (&'a str, Option<&'a [u8]>);

impl Scenario {
    fn on(files: &[Change]) -> Self {
        let mut repo = FakeRepository::default();
        repo.commit_on_head("base", "base", files);
        Self {
            repo,
            review: None,
            said: HashMap::new(),
        }
    }

    fn commit(&mut self, name: &str, message: &str, files: &[Change]) {
        self.repo.commit_on_head(name, message, files);
    }

    fn reset(&mut self, name: &str) {
        self.repo.head = Some(id(name));
    }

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

    fn review(&self) -> &CodeReview {
        self.review.as_ref().expect("a round added")
    }

    fn add(&mut self, new: Increment, base: Option<&ObjectId>) -> u32 {
        let vcs = self.repo.handle();
        let said = self
            .review
            .as_ref()
            .and_then(|review| range_moved(&vcs, review, &new, base));
        let baseline: Box<dyn CodeVersion> = match (base, new.version.history_point()) {
            (Some(base), _) => at_object(base),
            (None, Some(start)) => at_object(start.object()),
            (None, None) => stored(None, &Patch::default()),
        };
        let review = self
            .review
            .get_or_insert_with(|| code_review(baseline, Vec::new()));
        let number = review.next_round();
        let content = RoundContent {
            number,
            version: read_back(&new),
            note: Markdown::new(""),
            by: new.by,
        };
        review
            .restore_round(Round {
                content,
                at: atm_common::Instant::EPOCH,
            })
            .unwrap();
        self.said.insert(number.get(), said);
        number.get()
    }

    fn range(&mut self, base: &str, head: &str) -> u32 {
        let made = from_range(&self.repo.handle(), base, head, &by()).unwrap();
        self.add(made.round, Some(&made.base))
    }

    fn files(&mut self, paths: &[&str]) -> u32 {
        let paths: Vec<ProjectPath> = paths
            .iter()
            .map(|p| ProjectPath::parse(p).unwrap())
            .collect();
        let new = from_files(&self.repo.handle(), &paths, &by()).unwrap();
        self.add(new, None)
    }

    fn working(&mut self) -> u32 {
        let new = from_working(&self.repo.handle(), "HEAD", &by()).unwrap();
        self.add(new, None)
    }

    fn text(&self, n: u32, path: &str) -> Option<String> {
        let vcs = self.repo.handle();
        let tree = RoundTrees::new(self.review()).tree(&vcs, n).unwrap();
        vcs.file_in(&tree, path)
    }

    fn between(&self, since: RoundStart, n: u32) -> super::super::RoundView {
        between(
            &self.repo.handle(),
            &RoundTrees::new(self.review()),
            since,
            n,
        )
        .unwrap()
    }

    fn view(&self, since: RoundStart, n: u32) -> Vec<(String, char)> {
        self.between(since, n)
            .diff
            .files
            .into_iter()
            .map(|f| (f.path, f.status))
            .collect()
    }

    fn at_commit(&self, n: u32) -> bool {
        self.review().rounds()[usize::try_from(n - 1).unwrap()]
            .content
            .version
            .commit()
            .is_some()
    }

    fn place(&self, at: &ChainPlace, n: u32) -> Placement {
        let trees = RoundTrees::new(self.review());
        place(&self.repo.handle(), &trees, at.lines(), at.made_in.get(), n).unwrap()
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

#[expect(
    clippy::unnecessary_wraps,
    reason = "a Change's bytes, none deleting the file"
)]
fn text(s: &str) -> Option<&[u8]> {
    Some(s.as_bytes())
}

fn anchor(round: u32, path: &str, line: u32, quote: &str) -> ChainPlace {
    chain_place(round, path, line, quote)
}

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
    s.commit("c", &own("back"), &[("a.rs", text("1\n2\n3\n"))]);
    let second = s.range("b", "c");
    assert_eq!(s.text(second, "a.rs").as_deref(), Some("1\n2\n3\n"));
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("a.rs", 'M')])
    );
    assert_eq!(
        s.view(RoundStart::Base, second),
        shown(&[("gone.rs", 'D'), ("new.rs", 'A')])
    );
    let third = s.range("c", "c");
    assert_eq!(s.view(RoundStart::Round(second), third), shown(&[]));
    assert_eq!(s.text(third, "new.rs").as_deref(), Some("n\n"));
    assert_eq!(s.text(third, "gone.rs"), None);
}

#[test]
fn files_rounds_follow_a_document_through_its_edits() {
    let mut s = Scenario::on(&[("a.rs", text("1\n"))]);
    s.edit(&[("plan.md", text("# Plan\n\nstep 1\n"))]);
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
    let third = s.files(&["plan.md"]);
    assert_eq!(s.view(RoundStart::Round(second), third), shown(&[]));
}

fn added_lines(s: &Scenario, since: RoundStart, n: u32, path: &str) -> Vec<String> {
    let view = s.between(since, n);
    let mut out = Vec::new();
    let mut inside = false;
    for line in view.diff.patch.lines() {
        if let Some(header) = line.strip_prefix("diff --git ") {
            inside = header.ends_with(&format!(" b/{path}"));
        } else if inside && line.starts_with('+') && !line.starts_with("+++") {
            out.push(line[1..].to_owned());
        }
    }
    out
}

#[test]
#[ignore = "a file HEAD already has, added by --file in round 2 after a files round, shows whole, as added: the view since round 1 starts from round 1's tree, which holds only round 1's files, so every line is green though a few changed (Hakan, CR-443 c2)"]
fn a_file_head_has_added_by_file_in_round_two_shows_only_its_changed_lines() {
    let mut s = Scenario::on(&[("guide.md", text("# Guide\n\nstep 1\nstep 2\nstep 3\n"))]);
    s.edit(&[("plan.md", text("# Plan\n"))]);
    let first = s.files(&["plan.md"]);
    s.edit(&[
        ("plan.md", text("# Plan\n")),
        ("guide.md", text("# Guide\n\nstep 1\nstep two\nstep 3\n")),
    ]);
    let second = s.files(&["plan.md", "guide.md"]);
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("guide.md", 'M')])
    );
    assert_eq!(
        added_lines(&s, RoundStart::Round(first), second, "guide.md"),
        ["step two"]
    );
    assert_eq!(
        s.view(RoundStart::Base, second),
        shown(&[("guide.md", 'M'), ("plan.md", 'A')])
    );
    assert_eq!(
        added_lines(&s, RoundStart::Base, second, "guide.md"),
        ["step two"]
    );
}

#[test]
#[ignore = "the view from the base after a files round drops the files earlier rounds changed: a files round limits the view to its own files, so the review's code is missing from \"all rounds\""]
fn a_files_round_after_a_range_keeps_the_ranges_files_in_the_view_from_the_base() {
    let mut s = Scenario::on(&[
        ("a.rs", text("1\n2\n3\n")),
        ("guide.md", text("# Guide\n\nstep 1\nstep 2\nstep 3\n")),
    ]);
    s.commit("b", &own("first"), &[("a.rs", text("one\n2\n3\n"))]);
    let first = s.range("base", "b");
    s.edit(&[("guide.md", text("# Guide\n\nstep 1\nstep two\nstep 3\n"))]);
    let second = s.files(&["guide.md"]);
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("guide.md", 'M')])
    );
    assert_eq!(
        added_lines(&s, RoundStart::Round(first), second, "guide.md"),
        ["step two"]
    );
    assert_eq!(
        s.view(RoundStart::Base, second),
        shown(&[("a.rs", 'M'), ("guide.md", 'M')])
    );
}

#[test]
#[ignore = "a first round by --file of a file HEAD has shows it whole, as added, for the same reason: the round doesn't know the file was there"]
fn a_first_round_by_file_of_a_changed_file_shows_its_change() {
    let mut s = Scenario::on(&[("guide.md", text("# Guide\n\nstep 1\nstep 2\n"))]);
    s.edit(&[("guide.md", text("# Guide\n\nstep 1\nstep 2\nstep 3\n"))]);
    let first = s.files(&["guide.md"]);
    assert_eq!(s.view(RoundStart::Base, first), shown(&[("guide.md", 'M')]));
    assert_eq!(
        added_lines(&s, RoundStart::Base, first, "guide.md"),
        ["step 3"]
    );
}

#[test]
#[ignore = "a range after a files round shows its files whole, as added: the view since the files round starts from that round's tree, which holds only the files it names"]
fn a_range_then_a_files_round_then_a_range_show_what_each_changed() {
    let mut s = Scenario::on(&[("a.rs", text("1\n2\n3\n"))]);
    s.commit("b", &own("first"), &[("a.rs", text("one\n2\n3\n"))]);
    let first = s.range("base", "b");
    s.edit(&[("design.md", text("design\n"))]);
    let second = s.files(&["design.md"]);
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("design.md", 'A')])
    );
    s.commit(
        "c",
        &own("more"),
        &[
            ("design.md", text("design\n")),
            ("a.rs", text("one\ntwo\n3\n")),
        ],
    );
    let third = s.range("b", "c");
    assert_eq!(
        s.view(RoundStart::Round(second), third),
        shown(&[("a.rs", 'M')])
    );
    assert_eq!(
        s.view(RoundStart::Base, third),
        shown(&[("a.rs", 'M'), ("design.md", 'A')])
    );
}

struct Submodule {
    repo: FakeRepository,
}

impl Submodule {
    fn new(commits: &[(&str, &[Change])]) -> Self {
        let mut repo = FakeRepository::default();
        repo.shown_folder = Some("lib".into());
        for (name, files) in commits {
            repo.commit_on_head(name, name, files);
        }
        Self { repo }
    }

    fn link(name: &str) -> String {
        format!("Subproject commit {}\n", id(name))
    }
}

impl Scenario {
    fn with_submodule(files: &[Change], lib: &Submodule, at: &str) -> Self {
        let link = Submodule::link(at);
        let mut all: Vec<Change> = files.to_vec();
        all.push(("lib", Some(link.as_bytes())));
        let mut s = Self::on(&all);
        s.repo.submodules = vec![("lib".into(), Some(lib.repo.clone()))];
        s
    }

    fn move_submodule(&mut self, name: &str, message: &str, to: &str, files: &[Change]) {
        let link = Submodule::link(to);
        let mut all: Vec<Change> = files.to_vec();
        all.push(("lib", Some(link.as_bytes())));
        self.commit(name, message, &all);
    }
}

#[test]
#[ignore = "a range that moves a submodule lists only its pointer: the round shows `lib` changed, never the files the submodule's commits changed, so a task's work in a submodule can't be reviewed from the project"]
fn a_range_that_moves_a_submodule_lists_the_files_it_changed() {
    let lib = Submodule::new(&[
        ("lib0", &[("x.md", text("x\n")), ("y.md", text("y\n"))]),
        ("lib1", &[("x.md", text("x, changed\n"))]),
    ]);
    let mut s = Scenario::with_submodule(&[("a.rs", text("1\n"))], &lib, "lib0");
    s.move_submodule("b", &own("lib"), "lib1", &[]);
    let first = s.range("base", "b");
    assert_eq!(s.view(RoundStart::Base, first), shown(&[("lib/x.md", 'M')]));
    assert_eq!(
        added_lines(&s, RoundStart::Base, first, "lib/x.md"),
        ["x, changed"]
    );
}

#[test]
#[ignore = "a task's change to the project and a submodule isn't one review: the project's range shows the submodule as its pointer, and files from both are refused as \"in different repositories\""]
fn a_change_to_the_project_and_a_submodule_is_one_round() {
    let lib = Submodule::new(&[
        ("lib0", &[("x.md", text("x\n"))]),
        (
            "lib1",
            &[("x.md", text("x, changed\n")), ("z.md", text("z\n"))],
        ),
    ]);
    let mut s = Scenario::with_submodule(&[("a.rs", text("1\n"))], &lib, "lib0");
    s.move_submodule("b", &own("both"), "lib1", &[("a.rs", text("one\n"))]);
    let first = s.range("base", "b");
    assert_eq!(
        s.view(RoundStart::Base, first),
        shown(&[("a.rs", 'M'), ("lib/x.md", 'M'), ("lib/z.md", 'A')])
    );
}

#[test]
#[ignore = "a submodule moved again shows only its pointer between rounds: the view since the round before can't say which of its files changed"]
fn a_submodule_moved_again_shows_what_changed_since_the_round_before() {
    let lib = Submodule::new(&[
        ("lib0", &[("x.md", text("x\n")), ("y.md", text("y\n"))]),
        ("lib1", &[("x.md", text("x, changed\n"))]),
        ("lib2", &[("y.md", None)]),
    ]);
    let mut s = Scenario::with_submodule(&[("a.rs", text("1\n"))], &lib, "lib0");
    s.move_submodule("b", &own("lib"), "lib1", &[]);
    let first = s.range("base", "b");
    s.move_submodule("c", &own("lib again"), "lib2", &[]);
    let second = s.range("b", "c");
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("lib/y.md", 'D')])
    );
    assert_eq!(
        s.view(RoundStart::Base, second),
        shown(&[("lib/x.md", 'M'), ("lib/y.md", 'D')])
    );
}

#[test]
fn other_work_between_rounds_is_in_the_next_and_rounds_after_start_at_its_commit() {
    let mut s = Scenario::on(&[("a.rs", text("1\n2\n3\n")), ("b.rs", text("b\n"))]);
    s.commit("mine1", &own("first"), &[("a.rs", text("one\n2\n3\n"))]);
    let first = s.range("base", "mine1");
    s.commit("theirs", &other("theirs"), &[("b.rs", text("B\n"))]);
    s.commit("mine2", &own("second"), &[("a.rs", text("one\ntwo\n3\n"))]);
    let second = s.range("mine1", "mine2");
    assert!(s.at_commit(second));
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("a.rs", 'M'), ("b.rs", 'M')])
    );
    assert_eq!(s.text(second, "b.rs").as_deref(), Some("B\n"));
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
    assert_eq!(
        s.view(RoundStart::Base, third),
        shown(&[("a.rs", 'M'), ("b.rs", 'M')])
    );
}

#[test]
fn a_range_from_before_the_last_rounds_end_is_recorded_as_its_increment() {
    let mut s = Scenario::on(&[("a.rs", text("1\n2\n3\n"))]);
    s.commit("b", &own("first"), &[("a.rs", text("one\n2\n3\n"))]);
    let first = s.range("base", "b");
    s.commit("c", &own("second"), &[("a.rs", text("one\ntwo\n3\n"))]);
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
#[ignore = "ADR-018 §2, §4.3: other work stays in a round, shown as its task's lines by attribution (ATM-1129), never left out; this scenario becomes that task's"]
fn other_work_inside_the_first_round_is_left_out() {
    let mut s = Scenario::on(&[("a.rs", text("1\n2\n3\n")), ("b.rs", text("b\n"))]);
    s.commit("mine1", &own("first"), &[("a.rs", text("one\n2\n3\n"))]);
    s.commit("theirs", &other("theirs"), &[("b.rs", text("B\n"))]);
    s.commit("mine2", &own("second"), &[("a.rs", text("one\ntwo\n3\n"))]);
    let first = s.range("base", "mine2");
    assert_eq!(s.view(RoundStart::Base, first), shown(&[("a.rs", 'M')]));
}

#[test]
#[ignore = "ADR-018 C9: a merge from the base stays in the round, its lines the base's tasks' by attribution (ATM-1129); this scenario becomes that task's"]
fn a_merge_from_the_base_is_not_the_reviews_work() {
    let mut s = Scenario::on(&[("a.rs", text("1\n2\n3\n")), ("b.rs", text("b\n"))]);
    s.commit("mine1", &own("first"), &[("a.rs", text("one\n2\n3\n"))]);
    let first = s.range("base", "mine1");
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
#[ignore = "ADR-018 §4.6: a rebase between rounds is followed by the recorded Rewrite (ATM-1131); until then the round shows the commits the base gained"]
fn a_rebase_keeps_the_round_to_the_reviews_own_change() {
    let mut s = Scenario::on(&[("a.rs", text("1\n2\n3\n")), ("b.rs", text("b\n"))]);
    s.commit("mine1", &own("first"), &[("a.rs", text("one\n2\n3\n"))]);
    let first = s.range("base", "mine1");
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
#[ignore = "ADR-018 §2, §4.3: other work stays in a round, shown as its task's lines by attribution (ATM-1129), never left out; this scenario becomes that task's"]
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
    assert_eq!(
        s.view(RoundStart::Base, fourth),
        shown(&[("a.rs", 'M'), ("logo.png", 'A')])
    );
}

#[test]
fn binary_files_in_a_round_beside_other_work_are_its_commits() {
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
    assert!(s.at_commit(second));
    assert_eq!(
        s.text(second, "logo.png").as_deref(),
        std::str::from_utf8(PNG_TWO).ok()
    );
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("a.rs", 'M'), ("b.rs", 'M'), ("logo.png", 'M')])
    );
    s.commit("theirs2", &other("more"), &[("b.rs", text("BB\n"))]);
    s.commit("delete", &own("delete"), &[("logo.png", None)]);
    let third = s.range("change", "delete");
    assert_eq!(
        s.view(RoundStart::Round(second), third),
        shown(&[("b.rs", 'M'), ("logo.png", 'D')])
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
    s.edit(&[("a.rs", text("ONE\n")), ("logo.png", Some(PNG_TWO))]);
    let second = s.working();
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("a.rs", 'M'), ("logo.png", 'M')])
    );
}

#[test]
#[ignore = "a comment on a file a later files round doesn't name drifts: the files round's tree has only its own files, so the file looks gone though it didn't change"]
fn a_comment_on_a_file_a_later_files_round_doesnt_name_stays_where_it_was() {
    let mut s = Scenario::on(&[("a.rs", text("1\n2\n3\n"))]);
    s.commit("b", &own("first"), &[("a.rs", text("one\n2\n3\n"))]);
    let first = s.range("base", "b");
    s.edit(&[("plan.md", text("plan\n"))]);
    let second = s.files(&["plan.md"]);
    let on_a = anchor(first, "a.rs", 2, "2");
    assert_eq!(s.place(&on_a, second), Placement::At((2, 2)));
}

#[test]
fn a_comment_on_an_earlier_round_follows_lines_added_above_it() {
    let mut s = Scenario::on(&[("a.rs", text("1\n2\n3\n"))]);
    s.commit("b", &own("first"), &[("a.rs", text("1\n2\nthree\n"))]);
    let first = s.range("base", "b");
    s.commit("c", &own("second"), &[("a.rs", text("0\n1\n2\nthree\n"))]);
    let second = s.range("b", "c");
    let on_three = anchor(first, "a.rs", 3, "three");
    assert_eq!(s.place(&on_three, second), Placement::At((4, 4)));
}

#[test]
fn a_comment_on_a_document_stays_on_its_paragraph_as_rounds_write_around_it_and_rewrite_it_saying_so()
 {
    let doc = |lines: &[&str]| lines.join("\n") + "\n";
    let versions = [
        doc(&["# Plan"]),
        doc(&[
            "# Plan",
            "",
            "Intro.",
            "",
            "Steps run in order.",
            "Each waits.",
            "",
            "End.",
        ]),
        doc(&[
            "# Plan",
            "",
            "Why.",
            "Who.",
            "",
            "Intro.",
            "",
            "Steps run in order.",
            "Each waits.",
            "",
            "End.",
        ]),
        doc(&[
            "# Plan",
            "",
            "Why.",
            "Who.",
            "",
            "Intro.",
            "",
            "Steps run as a graph.",
            "Some at once.",
            "Each waits on its own.",
            "",
            "End.",
        ]),
        doc(&[
            "# Plan",
            "",
            "Why.",
            "Who.",
            "",
            "Steps run as a graph.",
            "Some at once.",
            "Each waits on its own.",
            "",
            "End.",
        ]),
    ];
    let mut s = Scenario::on(&[("plan.md", text(&versions[0]))]);
    s.commit("b", &own("first"), &[("plan.md", text(&versions[1]))]);
    let first = s.range("base", "b");
    s.commit("c", &own("above"), &[("plan.md", text(&versions[2]))]);
    let second = s.range("b", "c");
    s.commit("d", &own("inside"), &[("plan.md", text(&versions[3]))]);
    let third = s.range("c", "d");
    s.commit("e", &own("intro gone"), &[("plan.md", text(&versions[4]))]);
    let fourth = s.range("d", "e");
    let on_steps = anchor(first, "plan.md", 5, "Steps run in order.\nEach waits.");
    assert_eq!(s.place(&on_steps, second), Placement::At((8, 9)));
    let rewritten = |last| Placement::Drifted {
        last: Some(last),
        made_on: first,
        lines: (5, 6),
    };
    assert_eq!(s.place(&on_steps, third), rewritten((8, 10)));
    assert_eq!(s.place(&on_steps, fourth), rewritten((6, 8)));
    let on_intro = anchor(first, "plan.md", 3, "Intro.");
    assert!(
        matches!(s.place(&on_intro, fourth), Placement::Drifted { made_on, .. } if made_on == first),
        "its paragraph removed with nothing in its place"
    );
}

#[test]
fn a_comment_made_without_a_quote_is_found_again_by_its_lines_text_once_moved() {
    let mut s = Scenario::on(&[("plan.md", text("# Plan\n"))]);
    s.commit(
        "b",
        &own("first"),
        &[(
            "plan.md",
            text("# Plan\n\nThe budget is per sprint.\n\nEnd.\n"),
        )],
    );
    let first = s.range("base", "b");
    s.commit(
        "c",
        &own("moved"),
        &[(
            "plan.md",
            text("# Plan\n\nAsk Ana about the logo.\n\nEnd.\n\nThe budget is per sprint.\n"),
        )],
    );
    let second = s.range("b", "c");
    let unquoted = ChainPlace {
        snippet: None,
        ..anchor(first, "plan.md", 3, "")
    };
    assert_eq!(s.place(&unquoted, second), Placement::At((7, 7)));
}

fn ten(changed: usize, with: &str) -> String {
    (1..=10)
        .map(|n| {
            if n == changed {
                format!("{with}\n")
            } else {
                format!("{n}\n")
            }
        })
        .collect()
}

#[test]
fn a_range_that_renames_a_file_shows_it_renamed_with_only_its_changed_lines() {
    let mut s = Scenario::on(&[("a.rs", text(&ten(0, "")))]);
    let moved = ten(3, "three");
    s.commit(
        "b",
        &own("move"),
        &[("a.rs", None), ("lib/a.rs", text(&moved))],
    );
    let first = s.range("base", "b");
    assert_eq!(s.view(RoundStart::Base, first), shown(&[("lib/a.rs", 'R')]));
    assert_eq!(
        added_lines(&s, RoundStart::Base, first, "lib/a.rs"),
        ["three"]
    );
    assert_eq!(s.text(first, "a.rs"), None);
    assert_eq!(s.text(first, "lib/a.rs").as_deref(), Some(moved.as_str()));
}

#[test]
fn a_rename_between_rounds_shows_as_a_rename_since_the_round_before() {
    let mut s = Scenario::on(&[("a.rs", text(&ten(0, "")))]);
    s.commit("b", &own("first"), &[("a.rs", text(&ten(2, "two")))]);
    let first = s.range("base", "b");
    s.commit(
        "c",
        &own("move"),
        &[("a.rs", None), ("lib/a.rs", text(&ten(2, "two")))],
    );
    let second = s.range("b", "c");
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("lib/a.rs", 'R')])
    );
    assert_eq!(
        added_lines(&s, RoundStart::Round(first), second, "lib/a.rs"),
        Vec::<String>::new()
    );
    assert_eq!(
        s.view(RoundStart::Base, second),
        shown(&[("lib/a.rs", 'R')])
    );
}

#[test]
#[ignore = "a comment on a file renamed in a later round drifts: place diffs the two rounds' trees on the comment's path alone and reads that path in the later round, where the file isn't, so it looks gone though it only moved"]
fn a_comment_on_a_file_renamed_in_a_later_round_follows_it() {
    let mut s = Scenario::on(&[("a.rs", text(&ten(0, "")))]);
    s.commit("b", &own("first"), &[("a.rs", text(&ten(3, "three")))]);
    let first = s.range("base", "b");
    s.commit(
        "c",
        &own("move"),
        &[("a.rs", None), ("lib/a.rs", text(&ten(3, "three")))],
    );
    let second = s.range("b", "c");
    let on_three = anchor(first, "a.rs", 3, "three");
    assert_eq!(s.place(&on_three, second), Placement::At((3, 3)));
}

#[test]
fn a_rename_beside_other_work_is_a_rename_in_a_round_holding_both() {
    let mut s = Scenario::on(&[("a.rs", text(&ten(0, ""))), ("x.rs", text("x\n"))]);
    s.commit("b", &own("first"), &[("a.rs", text(&ten(2, "two")))]);
    let first = s.range("base", "b");
    s.commit("c", &other("theirs"), &[("x.rs", text("X\n"))]);
    s.commit(
        "d",
        &own("move"),
        &[("a.rs", None), ("lib/a.rs", text(&ten(2, "two")))],
    );
    let second = s.range("b", "d");
    assert!(s.at_commit(second));
    assert_eq!(
        s.view(RoundStart::Round(first), second),
        shown(&[("lib/a.rs", 'R'), ("x.rs", 'M')])
    );
    assert_eq!(s.text(second, "x.rs").as_deref(), Some("X\n"));
}
