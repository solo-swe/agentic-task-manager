//! CR-520 c15: `atm db migrate` converts an older atm's review folders once, in a folder of the test's own with the
//! fake repository: who checked a box is its line's commit's author, a box not committed yet is the fallback's; a
//! commit round's stored diff goes, a stored change's stays; a folder that can't be converted is left as it was; a
//! second run finds nothing to do.

use std::path::{Path, PathBuf};

use atm_common::review::{
    Anchor as OldAnchor, Chain as OldChain, ChainId, Comment as OldComment, ReviewHeader, ReviewId,
    ReviewRef, Round as OldRound, RoundKind, Side, Status,
};
use atm_common::test_dir::TestDir;
use atm_common::{Instant, Person, TaskHandle};
use atm_vcs::fake::{FakeRepository, id};
use atm_vcs::{CommitAuthor, LineNumber, LineOrigin};

use super::*;
use crate::code_review::ReviewModel;
use crate::code_review::{Anchor, CommitId};
use crate::files::comments_md::{self, CommentsFile};
use crate::files::review_md;
use crate::folder::format::{FolderText, RoundFile};

const FOLDER: &str = "CR-7-abcd";

fn at(minute: u32) -> Instant {
    Instant::parse(&format!("2026-12-01T10:{minute:02}:00Z")).unwrap()
}

fn ann() -> Actor {
    Actor::named("Ann")
}

fn header(number: u32, id_end: &str) -> ReviewHeader {
    ReviewHeader {
        id: ReviewId(format!("0193a1b2-0000-7000-8000-0000000{id_end}")),
        reference: ReviewRef::numbered(number),
        number,
        title: "The change".into(),
        status: Status::Waiting,
        tasks: vec![TaskHandle::parse("ATM-1").unwrap()],
        author: Some(Actor::named("claude:1")),
        worker: None,
        reviewers: vec![ann()],
        baseline: Some(id("base")),
        created: at(0),
        updated: at(40),
    }
}

fn round(number: u32, kind: RoundKind) -> OldRound {
    OldRound {
        number,
        kind,
        submodule: None,
        files: Vec::new(),
        by: Actor::named("claude:1"),
        at: at(number),
        note: None,
    }
}

fn top(id: &str, resolved: bool) -> OldComment {
    OldComment {
        id: atm_common::review::CommentId(id.into()),
        author: ann(),
        at: at(10),
        body: format!("{id} says"),
        resolved: Some(resolved),
        poke: false,
        replies: Vec::new(),
    }
}

/// The comments: t1 on round 1's line 2 (its box checked in the commit `reviewed`), t2 on the review (`c3`'s box
/// checked as `checked` says)
fn comments(checked: bool) -> String {
    let on_line = OldAnchor {
        round: Some(1),
        path: Some("f.rs".into()),
        side: Side::New,
        lines: Some((2, 2)),
        quote: Some("TWO".into()),
        origin: None,
    };
    comments_md::write(&CommentsFile {
        chains: vec![
            OldChain {
                id: ChainId("t1".into()),
                anchor: on_line,
                comments: vec![top("c1", true)],
            },
            OldChain {
                id: ChainId("t2".into()),
                anchor: OldAnchor {
                    round: Some(2),
                    ..OldAnchor::default()
                },
                comments: vec![top("c3", checked)],
            },
        ],
        unread: Vec::new(),
    })
}

fn relative(name: &str, file: &str) -> String {
    format!(".agentic-task-manager/reviews/{name}/{file}")
}

/// An older atm's folder `name`: its header, `comments`, and its rounds with the diffs it stored
fn old_folder(
    root: &Path,
    name: &str,
    header: &ReviewHeader,
    comments: &str,
    rounds: &[(OldRound, Option<&str>)],
) -> PathBuf {
    let folder = root.join(".agentic-task-manager/reviews").join(name);
    std::fs::create_dir_all(folder.join("rounds")).unwrap();
    std::fs::write(
        folder.join("review.md"),
        review_md::write(header, "What to check").unwrap(),
    )
    .unwrap();
    std::fs::write(folder.join("comments.md"), comments).unwrap();
    for (round, diff) in rounds {
        let json = serde_json::to_string_pretty(round).unwrap();
        std::fs::write(folder.join(format!("rounds/{}.json", round.number)), json).unwrap();
        if let Some(diff) = diff {
            std::fs::write(folder.join(format!("rounds/{}.diff", round.number)), diff).unwrap();
        }
    }
    folder
}

const ADDS: &str = "diff --git a/new.rs b/new.rs\nnew file mode 100644\n--- /dev/null\n+++ b/new.rs\n@@ -0,0 +1 @@\n+new\n";

/// `base` (f.rs: one, two, three), `a` (line two changed), `reviewed` (comments.md as committed, by Ann at 10:45); the
/// working copy's comments.md checks one box more; Bob is the clone's user
fn repository(committed: &str, working: &str) -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("f.rs", Some(b"one\ntwo\nthree\n"))]);
    repo.commit_on_head("a", "a", &[("f.rs", Some(b"one\nTWO\nthree\n"))]);
    let path = relative(FOLDER, "comments.md");
    repo.commit_on_head(
        "reviewed",
        "reviewed",
        &[(path.as_str(), Some(committed.as_bytes()))],
    );
    repo.commits.get_mut(&id("reviewed")).unwrap().author = Some(CommitAuthor {
        person: Person::of("Ann", Some("ann@example.com")).unwrap(),
        at: at(45),
    });
    repo.file(&path).data = working.as_bytes().to_vec();
    repo.user = Person::of("Bob", None);
    repo
}

fn read_back(folder: &Path) -> ReviewRecord {
    let rounds = std::fs::read_dir(folder.join("rounds"))
        .unwrap()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let number: u32 = name.strip_suffix(".json")?.parse().ok()?;
            let diff = std::fs::read_to_string(folder.join(format!("rounds/{number}.diff"))).ok();
            Some(RoundFile {
                number: crate::code_review::RoundNumber::new(number)?,
                json: std::fs::read_to_string(entry.path()).ok()?,
                diff,
            })
        })
        .collect();
    format::read(&FolderText {
        review_md: std::fs::read_to_string(folder.join("review.md")).unwrap(),
        comments_md: std::fs::read_to_string(folder.join("comments.md")).unwrap(),
        rounds,
    })
    .unwrap()
}

#[test]
fn an_older_folder_is_converted_once_with_who_checked_each_box() {
    let dir = TestDir::new();
    let folder = old_folder(
        dir.path(),
        FOLDER,
        &header(7, "00abcd"),
        &comments(true),
        &[
            (
                round(
                    1,
                    RoundKind::Range {
                        base: id("base").to_string(),
                        head: id("a").to_string(),
                    },
                ),
                Some("a range's diff"),
            ),
            (
                round(
                    2,
                    RoundKind::Working {
                        base: id("a").to_string(),
                    },
                ),
                Some(ADDS),
            ),
        ],
    );
    let vcs = repository(&comments(false), &comments(true)).handle();
    let store = FileStore::open(&dir.path().join(".agentic-task-manager")).unwrap();
    assert_eq!(
        store.migrate_folders(&*vcs).unwrap(),
        [ReviewConversion::Converted(FOLDER.into())]
    );
    let record = read_back(&folder);
    let ReviewModel::Code(code) = &record.review else {
        panic!("a code review");
    };
    assert_eq!(code.identity().number, 7);
    assert_eq!(code.covers, [TaskHandle::parse("ATM-1").unwrap()]);
    assert_eq!(code.baseline().commit(), Some(&CommitId::new(id("base"))));
    let commits: Vec<Option<&CommitId>> = code
        .rounds()
        .iter()
        .map(|r| r.content.version.commit())
        .collect();
    assert_eq!(commits, [Some(&CommitId::new(id("a"))), None]);
    assert!(
        !folder.join("rounds/1.diff").exists(),
        "a commit round's diff is derived"
    );
    assert_eq!(
        std::fs::read_to_string(folder.join("rounds/2.diff")).unwrap(),
        ADDS,
        "a stored change stays"
    );
    let [on_line, on_review] = code.chains() else {
        panic!("two chains: {:?}", code.chains());
    };
    assert_eq!(
        on_line.place.anchor,
        Anchor::Line(LineOrigin {
            commit: id("a"),
            path: ProjectPath::parse("f.rs").unwrap(),
            line: LineNumber(2),
        })
    );
    assert_eq!(
        on_line.resolution,
        Some(Resolution {
            by: ann(),
            at: at(45)
        }),
        "its box was checked in `reviewed`, by Ann"
    );
    assert_eq!(
        on_review.resolution,
        Some(Resolution {
            by: Actor::named("Bob"),
            at: at(40)
        }),
        "checked, not committed yet: the clone's user, when the review last changed"
    );
    assert_eq!(
        store.migrate_folders(&*vcs).unwrap(),
        [],
        "nothing left to convert"
    );
}

/// An earlier atm wrote a provisional task's key with its mark (`~ATM-1`, ATM-594): converted, the review covers the
/// key itself
#[test]
fn a_task_named_with_an_earlier_atms_mark_is_covered_by_its_key() {
    let dir = TestDir::new();
    let folder = old_folder(
        dir.path(),
        FOLDER,
        &header(7, "00abcd"),
        "",
        &[(
            round(
                1,
                RoundKind::Working {
                    base: id("a").to_string(),
                },
            ),
            Some(ADDS),
        )],
    );
    let review_md = folder.join("review.md");
    let text = std::fs::read_to_string(&review_md).unwrap();
    assert!(text.contains("tasks = [\"ATM-1\"]"), "{text}");
    std::fs::write(
        &review_md,
        text.replace("tasks = [\"ATM-1\"]", "tasks = [\"~ATM-1\"]"),
    )
    .unwrap();
    let vcs = repository("", "").handle();
    let store = FileStore::open(&dir.path().join(".agentic-task-manager")).unwrap();
    assert_eq!(
        store.migrate_folders(&*vcs).unwrap(),
        [ReviewConversion::Converted(FOLDER.into())]
    );
    let ReviewModel::Code(code) = read_back(&folder).review else {
        panic!("a code review");
    };
    assert_eq!(code.covers, [TaskHandle::parse("ATM-1").unwrap()]);
}

/// A folder that can't be converted is left as it was, said why; the others are converted all the same
#[test]
fn a_folder_that_cant_be_converted_is_left_as_it_was() {
    let dir = TestDir::new();
    let files = old_folder(
        dir.path(),
        "CR-8-beef",
        &header(8, "00beef"),
        "",
        &[(round(1, RoundKind::Files), None)],
    );
    let before = std::fs::read_to_string(files.join("review.md")).unwrap();
    old_folder(
        dir.path(),
        FOLDER,
        &header(7, "00abcd"),
        "",
        &[(
            round(
                1,
                RoundKind::Range {
                    base: id("base").to_string(),
                    head: id("a").to_string(),
                },
            ),
            None,
        )],
    );
    let vcs = repository("", "").handle();
    let store = FileStore::open(&dir.path().join(".agentic-task-manager")).unwrap();
    assert_eq!(
        store.migrate_folders(&*vcs).unwrap(),
        [
            ReviewConversion::Converted(FOLDER.into()),
            ReviewConversion::Refused {
                review: "CR-8-beef".into(),
                reason: "CR-8 can't be converted: round 1's diff (rounds/1.diff) is missing".into(),
            },
        ]
    );
    assert_eq!(
        std::fs::read_to_string(files.join("review.md")).unwrap(),
        before
    );
    assert!(!format::is_current(&before));
}

#[test]
fn checked_boxes_are_the_top_level_comments_checked() {
    let text = "## f.rs:1 · round 1 · t1\n- [x] **Ann** · 2026-12-01T10:00:00Z · c1\n  - [x] **Ann** · t · c2\n- [ ] **Ann** · t · c3\n- [x] **Ann** · t · cX\n";
    assert_eq!(checked_boxes(text), [(1, CommentId("c1".into()))]);
    assert_eq!(checked_boxes(""), []);
}
