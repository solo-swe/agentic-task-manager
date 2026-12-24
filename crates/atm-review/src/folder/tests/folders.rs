//! The folder store in a test's own task folder, outside git: reviews kept and read back by another store, the
//! counter, reviews of two clones sharing a number, folders it can't read or that are links, what it reports and
//! keeps, and every store's promises (`store_contract`).

use std::path::Path;

use super::super::format::{self, ReviewRecord};
use super::super::{FileStore, OLDER_ATM, folder_name};
use crate::code_review::{CodeReview, CommentKind, Increment, Markdown, ReviewModel};
use crate::files::review_md;
use crate::model::{
    Actor, Anchor, FileChange, FileStatus, ReviewHeader, ReviewRef, RoundKind, Status,
};
use crate::records::{change_data, keep_opened, round_content, start_chain};
use crate::rules::{Reviews, Verdict};
use crate::store::{ReviewFilter, ReviewStore};
use crate::test_support::{commit_round, opened, stored_change, stored_round};
use crate::test_support::{file_store, fixed_clock, identity_of, served};
use atm_common::test_dir::TestDir;

fn agent() -> Actor {
    Actor::from("claude:0f56a916")
}
fn hakan() -> Actor {
    Actor::from("Hakan Serce")
}
/// A commit as atm records it, a full ID (ATM-659)
fn base() -> String {
    "a1".repeat(20)
}
/// The working copy on a1…, changing src/a.rs: a round that stores its change
pub(super) fn first_round() -> Increment {
    stored_round(
        Some(&base()),
        "diff --git a/src/a.rs b/src/a.rs\n+one\n",
        &agent(),
    )
}
/// A review of the working copy on a1…, and its first round ([`first_round`])
pub(super) fn new_review(title: &str) -> (CodeReview, Increment) {
    let mut review = opened(
        title,
        Status::Waiting,
        &["ATM-482"],
        Some(&agent()),
        Some(&base()),
    );
    review.data.summary = Markdown::new("Why and what.");
    review.data.reviewers = vec![hakan()];
    (review, first_round())
}
/// `new` kept in `store`, as given: its header
pub(super) fn keep(
    store: &mut (impl ReviewStore + ?Sized),
    new: &(CodeReview, Increment),
) -> atm_common::Result<ReviewHeader> {
    keep_opened(store, new.0.clone(), &new.1)
}
#[test]
fn a_review_is_kept_in_its_folder_and_read_back_by_another_store() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(".agentic-task-manager");
    let mut store = file_store(&task_dir);
    let mut reviews = Reviews::new(&mut store);
    let (review, first) = new_review("Claim hold on Windows");
    let header = reviews.create(review, &first).unwrap();
    assert_eq!(header.reference, ReviewRef::numbered(1));
    let cr = header.reference.clone();
    let anchor = Anchor {
        round: Some(1),
        path: Some("src/a.rs".into()),
        lines: Some((3, 4)),
        quote: Some("let shell = 0;".into()),
        ..Anchor::default()
    };
    let question = reviews
        .comment(&cr, &anchor, "Why?", &hakan())
        .unwrap()
        .comment;
    reviews.reply(&cr, &question, "Because.", &agent()).unwrap();
    reviews
        .submit(&cr, Verdict::RequestChanges, None, None, &hakan())
        .unwrap();
    let second = stored_round(Some(&base()), "diff --git a/x b/x\n+two\n", &agent());
    assert_eq!(
        reviews
            .add_round(&cr, &second)
            .unwrap()
            .round
            .content
            .number
            .get(),
        2
    );

    let folder = task_dir.join("reviews").join(folder_name(1, &header.id));
    for file in [
        "review.md",
        "comments.md",
        "rounds/1.json",
        "rounds/1.diff",
        "rounds/2.diff",
    ] {
        assert!(folder.join(file).is_file(), "{file}");
    }
    let comments = std::fs::read_to_string(folder.join("comments.md")).unwrap();
    assert!(
        comments.starts_with("## src/a.rs:3 · round 1 · t1\n<!-- chain ")
            && comments.contains("\n> let shell = 0;\n"),
        "{comments}"
    );
    let review_md = std::fs::read_to_string(folder.join("review.md")).unwrap();
    assert!(format::is_current(&review_md), "{review_md}");

    // Another store (another process) reads the same
    let again = FileStore::open(&task_dir).unwrap();
    let review = served(&again, &cr).unwrap();
    assert_eq!(review.header.status, Status::Waiting);
    assert_eq!(review.rounds.len(), 2);
    assert_eq!(review.chains[0].comments[0].replies[0].body, "Because.");
    assert_eq!(
        stored_change(&again.review(&header.reference).unwrap(), 2)
            .unwrap()
            .0,
        "diff --git a/x b/x\n+two\n"
    );
    assert_eq!(
        served(&again, &ReviewRef(header.id.0.clone()))
            .unwrap()
            .header
            .id,
        header.id
    );
    assert_eq!(again.list(&ReviewFilter::default()).unwrap().len(), 1);
    assert_eq!(again.problems().unwrap(), Vec::<String>::new());
}

/// ATM-674, audit R10: a round's diff is written before its JSON, so a round stopped between the two leaves no round
/// without its diff: here its diff can't be written (a folder is in its place), and no round 2 is there
#[test]
fn a_round_whose_diff_cant_be_written_is_no_round() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(".agentic-task-manager");
    let mut store = file_store(&task_dir);
    let mut reviews = Reviews::new(&mut store);
    let (review, first) = new_review("Rounds");
    let header = reviews.create(review, &first).unwrap();
    let rounds = task_dir
        .join("reviews")
        .join(folder_name(1, &header.id))
        .join("rounds");
    std::fs::create_dir_all(rounds.join("2.diff")).unwrap();
    assert!(reviews.add_round(&header.reference, &first).is_err());
    assert!(!rounds.join("2.json").exists(), "no round without its diff");
    let again = FileStore::open(&task_dir).unwrap();
    assert_eq!(served(&again, &header.reference).unwrap().rounds.len(), 1);
}

/// ADR-018 §4.1 (ATM-1071): a commit round is its JSON alone, no diff written; read back as written, and its stored
/// diff none
#[test]
fn a_commit_round_is_kept_with_no_diff() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(".agentic-task-manager");
    let mut store = file_store(&task_dir);
    let mut reviews = Reviews::new(&mut store);
    let (review, first) = new_review("Rounds");
    let header = reviews.create(review, &first).unwrap();
    let commit = commit_round(&"c3".repeat(20), &agent());
    assert_eq!(
        reviews
            .add_round(&header.reference, &commit)
            .unwrap()
            .round
            .content
            .number
            .get(),
        2
    );
    let rounds = task_dir
        .join("reviews")
        .join(folder_name(1, &header.id))
        .join("rounds");
    assert!(rounds.join("2.json").is_file());
    assert!(!rounds.join("2.diff").exists(), "no diff stored");
    // Nor the files it changed: derived from its commits when read (ADR-018 §7)
    let stored = std::fs::read_to_string(rounds.join("2.json")).unwrap();
    assert!(!stored.contains("\"files\""), "{stored}");
    let again = FileStore::open(&task_dir).unwrap();
    let review = served(&again, &header.reference).unwrap();
    assert_eq!(
        review.rounds[1].kind,
        RoundKind::Commit {
            commit: "c3".repeat(20),
            version: std::num::NonZeroU32::MIN,
        }
    );
    assert_eq!(review.rounds[1].files, Vec::new());
    assert_eq!(
        review.rounds[0].files,
        [FileChange {
            path: "src/a.rs".into(),
            status: FileStatus::Modified,
            binary: false,
        }],
        "a stored change's read from it"
    );
    assert!(matches!(
        stored_change(&again.review(&header.reference).unwrap(), 2),
        Err(atm_common::Error::NotFound(_))
    ));
    assert_eq!(again.problems().unwrap(), Vec::<String>::new());
}

#[test]
fn outside_git_the_counter_is_in_the_reviews_folder() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(".agentic-task-manager");
    let mut store = file_store(&task_dir);
    keep(&mut store, &new_review("one")).unwrap();
    assert!(task_dir.join("reviews/counter.json").is_file());
    assert_eq!(keep(&mut store, &new_review("two")).unwrap().number, 2);
}

/// ATM-987: a store opened only to read has no git to ask where the clone counts, so it numbers no review and
/// writes nothing
#[test]
fn a_store_opened_to_read_numbers_no_review() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(".agentic-task-manager");
    // Without its git, it can't number one; without its clock either, it stamps nothing
    let without_git = FileStore::open(&task_dir)
        .unwrap()
        .with_clock(fixed_clock());
    for (mut store, refusal) in [
        (without_git, "it numbers no review"),
        (FileStore::open(&task_dir).unwrap(), "it stamps no change"),
    ] {
        let refused = keep(&mut store, &new_review("one")).unwrap_err();
        assert!(refused.to_string().contains(refusal), "{refused}");
        assert!(!task_dir.join("reviews").join("counter.json").exists());
        assert_eq!(store.list(&ReviewFilter::default()).unwrap().len(), 0);
    }
}

/// ATM-987: a store opened to read, without its clock, changes no review: refused before anything is written
#[test]
fn a_store_opened_to_read_changes_no_review() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(".agentic-task-manager");
    let header = keep(&mut file_store(&task_dir), &new_review("one")).unwrap();
    let mut reader = FileStore::open(&task_dir).unwrap();
    let before =
        std::fs::read_to_string(reader.folder_of(&identity_of(&header)).join("review.md")).unwrap();
    let review = reader.review(&header.reference).unwrap();
    let refused = start_chain(
        &mut reader,
        &review,
        &Anchor::default(),
        CommentKind::Remark,
        "a comment",
        &hakan(),
    )
    .unwrap_err();
    assert!(
        refused.to_string().contains("it stamps no change"),
        "{refused}"
    );
    let refused =
        change_data(&mut reader, &review, |data| data.status = Status::Approved).unwrap_err();
    assert!(
        refused.to_string().contains("it stamps no change"),
        "{refused}"
    );
    assert_eq!(
        std::fs::read_to_string(reader.folder_of(&identity_of(&header)).join("review.md")).unwrap(),
        before,
        "nothing written"
    );
}

/// A review written as another clone would have, with its own number: its folder's files, its first round's
/// included.
fn plant(task_dir: &Path, number: u32, title: &str, created: &str) -> ReviewHeader {
    let (mut review, first) = new_review(title);
    review.data.summary = Markdown::new("");
    review.data.reviewers = Vec::new();
    review.covers = Vec::new();
    let at = atm_common::Instant::parse(created).unwrap();
    let id = review.identity().id.clone();
    let first = round_content(&review, &first).unwrap();
    let record = ReviewRecord::opened(review, first, number, at).unwrap();
    let text = format::write(&record).unwrap();
    let folder = task_dir.join("reviews").join(folder_name(number, &id));
    std::fs::create_dir_all(folder.join("rounds")).unwrap();
    std::fs::write(folder.join("review.md"), &text.review_md).unwrap();
    std::fs::write(folder.join("comments.md"), &text.comments_md).unwrap();
    for round in &text.rounds {
        let named = |ext: &str| folder.join(format!("rounds/{}.{ext}", round.number));
        std::fs::write(named("json"), &round.json).unwrap();
        if let Some(diff) = &round.diff {
            std::fs::write(named("diff"), diff).unwrap();
        }
    }
    crate::wire::review(&record.review).header
}

/// CR-520 c15: a folder an older atm wrote is read once `atm db migrate` converted it; until then it is unreadable,
/// saying so, and the others are read
#[test]
fn a_folder_an_older_atm_wrote_is_unreadable_until_it_is_migrated() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(".agentic-task-manager");
    plant(&task_dir, 1, "Converted", "2026-11-17T03:00:00Z");
    let mut older = plant(&task_dir, 2, "Older", "2026-11-17T04:00:00Z");
    let folder = task_dir.join("reviews").join(folder_name(2, &older.id));
    older.baseline = None;
    std::fs::write(
        folder.join("review.md"),
        review_md::write(&older, "Written by atm 0.51.").unwrap(),
    )
    .unwrap();
    let store = FileStore::open(&task_dir).unwrap();
    let titles: Vec<String> = store
        .list(&ReviewFilter::default())
        .unwrap()
        .into_iter()
        .map(|r| r.data().title.as_str().to_owned())
        .collect();
    assert_eq!(titles, ["Converted"]);
    let unreadable = store.unreadable().unwrap();
    assert_eq!(unreadable.len(), 1, "{unreadable:?}");
    assert_eq!(unreadable[0].reference, "CR-2");
    assert!(unreadable[0].problem.contains(OLDER_ATM), "{unreadable:?}");
    let asked = served(&store, &ReviewRef::numbered(2)).unwrap_err();
    assert!(asked.to_string().contains(OLDER_ATM), "{asked}");
}

#[test]
fn two_clones_cr_8_are_cr_8_1_and_cr_8_2_and_cr_8_names_both() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(".agentic-task-manager");
    let later = plant(&task_dir, 8, "Mine", "2026-11-17T05:00:00Z");
    let earlier = plant(&task_dir, 8, "Theirs", "2026-11-17T04:00:00Z");
    plant(&task_dir, 7, "Alone", "2026-11-17T03:00:00Z");
    let store = file_store(&task_dir);
    assert_eq!(
        served(&store, &ReviewRef("CR-8.1".into()))
            .unwrap()
            .header
            .id,
        earlier.id
    );
    assert_eq!(
        served(&store, &ReviewRef("CR-8.2".into()))
            .unwrap()
            .header
            .id,
        later.id
    );
    // The model read the same way is under the reference the store gives it, with its ID and number
    let model = store.review(&ReviewRef("CR-8.1".into())).unwrap();
    let identity = model.identity();
    assert_eq!(
        (&identity.id, identity.number, identity.reference.0.as_str()),
        (&earlier.id, 8, "CR-8.1")
    );
    assert_eq!(model.data().title.as_str(), "Theirs");
    assert_eq!(
        served(&store, &ReviewRef::numbered(7))
            .unwrap()
            .header
            .title,
        "Alone"
    );
    let both = served(&store, &ReviewRef::numbered(8))
        .unwrap_err()
        .to_string();
    assert!(
        both.contains("CR-8.1 (Theirs)") && both.contains("CR-8.2 (Mine)"),
        "{both}"
    );
    // The next number is past them all
    let mut store = store;
    assert_eq!(keep(&mut store, &new_review("next")).unwrap().number, 9);
}

// ATM-1113: a review is found from the folders its reference or ID names, with the reference a full read gives it
#[test]
fn a_review_is_found_by_its_reference_or_its_id_with_the_reference_its_number_gives() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(".agentic-task-manager");
    let later = plant(&task_dir, 8, "Mine", "2026-11-17T05:00:00Z");
    plant(&task_dir, 8, "Theirs", "2026-11-17T04:00:00Z");
    let alone = plant(&task_dir, 7, "Alone", "2026-11-17T03:00:00Z");
    let store = file_store(&task_dir);
    let by_id = served(&store, &ReviewRef(later.id.0.clone())).unwrap();
    assert_eq!(by_id.header.reference.0, "CR-8.2");
    assert_eq!(by_id.header.title, "Mine");
    assert_eq!(
        served(&store, &ReviewRef::numbered(7)).unwrap().header.id,
        alone.id
    );
    let missing = served(&store, &ReviewRef::numbered(9)).unwrap_err();
    assert!(
        matches!(missing, atm_common::Error::NotFound(_)),
        "{missing}"
    );
    // Neither a number nor an ID's tag: looked for in every folder, and none is it
    let neither = served(&store, &ReviewRef("CR-x".into())).unwrap_err();
    assert!(
        matches!(neither, atm_common::Error::NotFound(_)),
        "{neither}"
    );
}

#[test]
fn a_review_beside_an_unreadable_folder_is_found_and_the_unreadable_one_says_why() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(".agentic-task-manager");
    plant(&task_dir, 1, "Fine", "2026-11-17T03:00:00Z");
    std::fs::create_dir_all(task_dir.join("reviews/CR-2-abcd")).unwrap();
    std::fs::write(task_dir.join("reviews/CR-2-abcd/review.md"), "not a header").unwrap();
    let store = file_store(&task_dir);
    assert_eq!(
        served(&store, &ReviewRef::numbered(1))
            .unwrap()
            .header
            .title,
        "Fine"
    );
    let why = served(&store, &ReviewRef::numbered(2))
        .unwrap_err()
        .to_string();
    assert!(why.starts_with("CR-2 can't be read: "), "{why}");
}

#[test]
fn a_review_in_a_folder_of_another_number_is_still_found() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(".agentic-task-manager");
    let header = plant(&task_dir, 6, "Moved", "2026-11-17T03:00:00Z");
    let reviews = task_dir.join("reviews");
    std::fs::rename(
        reviews.join(folder_name(6, &header.id)),
        reviews.join(folder_name(5, &header.id)),
    )
    .unwrap();
    let store = file_store(&task_dir);
    assert_eq!(
        served(&store, &ReviewRef::numbered(6))
            .unwrap()
            .header
            .title,
        "Moved"
    );
}

#[test]
fn a_review_folder_that_cant_be_read_is_reported_and_the_others_are_listed() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(".agentic-task-manager");
    plant(&task_dir, 1, "Fine", "2026-11-17T03:00:00Z");
    std::fs::create_dir_all(task_dir.join("reviews/CR-2-abcd")).unwrap();
    std::fs::write(task_dir.join("reviews/CR-2-abcd/review.md"), "not a header").unwrap();
    let store = FileStore::open(&task_dir).unwrap();
    assert_eq!(store.list(&ReviewFilter::default()).unwrap().len(), 1);
    let problems = store.problems().unwrap();
    assert!(problems[0].starts_with("CR-2-abcd: "), "{problems:?}");
}

#[cfg(unix)]
#[test]
fn a_symlinked_reviews_folder_or_review_is_refused() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(".agentic-task-manager");
    let elsewhere = dir.path().join("elsewhere");
    let planted = plant(&elsewhere, 3, "Planted", "2026-11-17T03:00:00Z");
    std::fs::create_dir_all(task_dir.join("reviews")).unwrap();
    let target = elsewhere.join("reviews").join(folder_name(3, &planted.id));
    std::os::unix::fs::symlink(&target, task_dir.join("reviews/CR-3-ffff")).unwrap();
    let store = FileStore::open(&task_dir).unwrap();
    assert_eq!(store.list(&ReviewFilter::default()).unwrap().len(), 0);
    assert!(store.problems().unwrap()[0].contains("symlink"));

    let linked = dir.path().join("linked");
    std::fs::create_dir_all(&linked).unwrap();
    std::os::unix::fs::symlink(elsewhere.join("reviews"), linked.join("reviews")).unwrap();
    assert!(
        FileStore::open(&linked)
            .unwrap_err()
            .to_string()
            .contains("symlink")
    );
}

/// A store on a fresh task folder outside git, and the folder (kept while the store is used).
fn fresh() -> (TestDir, FileStore) {
    let dir = TestDir::new();
    let store = file_store(&dir.path().join(".agentic-task-manager"));
    (dir, store)
}

/// The folder's revision moves with each file a change writes, without reading a review; an empty folder's is nothing
#[test]
fn the_revision_moves_when_a_review_changes() {
    let (_dir, mut store) = fresh();
    assert_eq!(store.revision(), atm_common::Revision::of_folder(0, 0));
    let header = keep(&mut store, &new_review("Stamped")).unwrap();
    let created = store.revision();
    assert_ne!(created, atm_common::Revision::of_folder(0, 0));
    poke(&mut store, &header);
    assert_ne!(store.revision(), created);
}

/// `header`'s review poked by Hakan: the poke's ID
fn poke(store: &mut FileStore, header: &ReviewHeader) -> atm_common::review::CommentId {
    let review = store.review(&header.reference).unwrap();
    start_chain(
        store,
        &review,
        &Anchor::default(),
        CommentKind::Poke,
        "Any news?",
        &hakan(),
    )
    .unwrap()
    .comment
}

/// A poke is kept on the review as a comment of its own
#[test]
fn a_poke_is_kept_on_the_review() {
    let (_dir, mut store) = fresh();
    let header = keep(&mut store, &new_review("Poked")).unwrap();
    let poke = poke(&mut store, &header);
    let review = store.review(&header.reference).unwrap();
    let (_, comment) = review.published_comment(&poke).unwrap();
    assert_eq!(comment.content.body.as_str(), "Any news?");
    assert_eq!(comment.content.kind, CommentKind::Poke);
}

/// A round file that can't be read makes its review one that can't be read, saying which
#[test]
fn a_review_with_a_round_that_cant_be_read_says_why() {
    let (_dir, mut store) = fresh();
    let header = keep(&mut store, &new_review("Broken")).unwrap();
    let file = store
        .folder_of(&identity_of(&header))
        .join("rounds")
        .join("1.json");
    std::fs::write(&file, "{").unwrap();
    let read = served(&store, &header.reference);
    assert!(read.is_err(), "{read:?}");
}

/// The commit that added a review is the first in its history to have the review's header file, named as git names
/// it; none before it is committed
#[test]
fn the_commit_adding_a_review_is_found_by_its_header_file() {
    let (_dir, mut store) = fresh();
    let header = keep(&mut store, &new_review("Named")).unwrap();
    let file = format!(
        ".agentic-task-manager/reviews/{}/review.md",
        folder_name(header.number, &header.id)
    );
    let mut repo = atm_vcs::fake::FakeRepository::default();
    repo.commit_on_head("before", "before", &[("a.rs", Some(b"a\n"))]);
    assert_eq!(
        store.added_in_history(&repo.handle(), &identity_of(&header)),
        None
    );
    let added = repo.commit_on_head("added", "added", &[(file.as_str(), Some(b"x\n"))]);
    repo.commit_on_head("after", "after", &[("a.rs", Some(b"b\n"))]);
    assert_eq!(
        store.added_in_history(&repo.handle(), &identity_of(&header)),
        Some(added)
    );
}

/// Without the runtime's git, no commit is looked for
#[test]
fn a_store_without_git_finds_no_commit_adding_a_review() {
    let (_dir, mut store) = fresh();
    let header = keep(&mut store, &new_review("Named")).unwrap();
    assert_eq!(ReviewStore::added_in(&store, &identity_of(&header)), None);
}

#[test]
fn a_store_shows_its_folder() {
    let (dir, store) = fresh();
    let shown = format!("{store:?}");
    assert!(shown.starts_with("FileStore"), "{shown}");
    assert!(
        shown.contains(&format!(
            "{:?}",
            dir.path().join(".agentic-task-manager").join("reviews")
        )),
        "{shown}"
    );
}

/// A rewrite is a file of `rewrites/`, named by its heads; one that isn't a rewrite (malformed, a commit ID that isn't
/// a full one, a symlink, another kind of file) is left out, the rest still read
#[test]
fn rewrites_are_files_beside_the_reviews_and_what_isnt_one_is_left_out() {
    use crate::code_review::Rewrite;
    let (dir, mut store) = fresh();
    let rewrites = dir.path().join(".agentic-task-manager").join("rewrites");
    let kept: Rewrite = serde_json::from_str(&format!(
        r#"{{"source":"hook","edit":"amend","pairs":[{{"old":"{}","new":"{}","line_moves":{{}}}}]}}"#,
        "a".repeat(40),
        "b".repeat(40)
    ))
    .unwrap();
    store.record_rewrite(&kept).unwrap();
    let name = format!("{}-{}.json", "a".repeat(40), "b".repeat(40));
    assert!(rewrites.join(&name).is_file());
    std::fs::write(rewrites.join("broken.json"), "{").unwrap();
    std::fs::write(
        rewrites.join("short.json"),
        r#"{"source":"hook","edit":"amend","pairs":[{"old":"abc","new":null,"line_moves":{}}]}"#,
    )
    .unwrap();
    std::fs::write(rewrites.join("notes.txt"), "not a rewrite").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(rewrites.join(&name), rewrites.join("linked.json")).unwrap();
    assert_eq!(store.rewrites().unwrap(), [kept]);
}

/// Every store's promises (`store_contract`), kept by the folder's
mod contract {
    use super::fresh;
    use crate::store_contract as contract;

    #[test]
    fn an_empty_store_lists_and_finds_nothing() {
        contract::an_empty_store_lists_and_finds_nothing(&mut fresh().1);
    }

    #[test]
    fn a_new_review_is_kept_numbered_with_its_first_round() {
        let (_dir, mut store) = fresh();
        contract::a_new_review_is_kept_numbered_with_its_first_round(&mut store);
    }

    #[test]
    fn a_new_live_review_is_kept_with_its_baseline_and_no_round() {
        let (_dir, mut store) = fresh();
        contract::a_new_live_review_is_kept_with_its_baseline_and_no_round(&mut store);
    }

    #[test]
    fn reviews_are_listed_newest_first_and_filtered() {
        let (_dir, mut store) = fresh();
        contract::reviews_are_listed_newest_first_and_filtered(&mut store);
    }

    #[test]
    fn a_review_is_read_in_the_model_by_its_reference_or_id() {
        let (_dir, mut store) = fresh();
        contract::a_review_is_read_in_the_model_by_its_reference_or_id(&mut store);
    }

    #[test]
    fn a_new_review_with_rounds_or_chains_is_refused() {
        let (_dir, mut store) = fresh();
        contract::a_new_review_with_rounds_or_chains_is_refused(&mut store);
    }

    #[test]
    fn what_it_keeps_is_stamped_by_the_store() {
        let (_dir, mut store) = fresh();
        contract::what_it_keeps_is_stamped_by_the_store(&mut store);
    }

    #[test]
    fn a_taken_id_is_the_next_free_one() {
        let (_dir, mut store) = fresh();
        contract::a_taken_id_is_the_next_free_one(&mut store);
    }

    #[test]
    fn a_reviews_header_and_rounds_are_changed_as_asked() {
        let (_dir, mut store) = fresh();
        contract::a_reviews_header_and_rounds_are_changed_as_asked(&mut store);
    }

    #[test]
    fn comments_are_kept_replied_to_edited_and_resolved() {
        let (_dir, mut store) = fresh();
        contract::comments_are_kept_replied_to_edited_and_resolved(&mut store);
    }

    #[test]
    fn a_draft_is_a_comment_kept_unserved_until_published() {
        let (_dir, mut store) = fresh();
        contract::a_draft_is_a_comment_kept_unserved_until_published(&mut store);
    }

    #[test]
    fn a_review_imported_is_kept_whole_and_replaces_its_own() {
        let (_dir, mut store) = fresh();
        contract::a_review_imported_is_kept_whole_and_replaces_its_own(&mut store);
    }

    #[test]
    fn writes_answer_with_what_they_changed_and_the_version() {
        let (_dir, mut store) = fresh();
        contract::writes_answer_with_what_they_changed_and_the_version(&mut store);
    }

    #[test]
    fn every_method_on_a_review_it_hasnt_is_not_found() {
        let (_dir, mut store) = fresh();
        contract::every_method_on_a_review_it_hasnt_is_not_found(&mut store);
    }

    #[test]
    fn rewrites_are_recorded_once_by_name_and_listed_by_it() {
        let (_dir, mut store) = fresh();
        contract::rewrites_are_recorded_once_by_name_and_listed_by_it(&mut store);
    }
}

#[test]
fn reviews_sharing_a_number_and_a_time_are_ordered_by_their_ids() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(".agentic-task-manager");
    let a = plant(&task_dir, 4, "A", "2026-11-17T03:00:00Z");
    let b = plant(&task_dir, 4, "B", "2026-11-17T03:00:00Z");
    let (low, high) = if a.id < b.id { (a, b) } else { (b, a) };
    let store = FileStore::open(&task_dir).unwrap();
    let reference = |n: &str| served(&store, &ReviewRef(n.into())).unwrap().header.id;
    assert_eq!(
        (reference("CR-4.1"), reference("CR-4.2")),
        (low.id, high.id)
    );
    assert!(matches!(
        store.review(&ReviewRef("CR-4.3".into())),
        Err(atm_common::Error::NotFound(_))
    ));
    assert!(matches!(
        store.review(&ReviewRef("CR-4".into())),
        Err(atm_common::Error::Invalid(_))
    ));
}

#[test]
fn other_entries_in_the_reviews_folder_are_left_alone() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(".agentic-task-manager");
    plant(&task_dir, 1, "One", "2026-11-17T03:00:00Z");
    std::fs::create_dir_all(task_dir.join("reviews/notes")).unwrap();
    std::fs::write(task_dir.join("reviews/README.md"), "hi").unwrap();
    std::fs::write(task_dir.join("reviews/CR-2-abcd"), "a file, not a folder").unwrap();
    let store = FileStore::open(&task_dir).unwrap();
    assert_eq!(store.list(&ReviewFilter::default()).unwrap().len(), 1);
    // A file named like a review's folder can't be read as one, and is reported
    let problems = store.problems().unwrap();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].starts_with("CR-2-abcd: "), "{problems:?}");
}

#[test]
fn a_review_atm_cant_read_is_kept_with_its_folder_its_reference_and_why() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(".agentic-task-manager");
    plant(&task_dir, 1, "Fine", "2026-11-17T03:00:00Z");
    // A status a newer atm wrote, and a review.md that isn't one
    let newer = plant(&task_dir, 13, "Newer", "2026-11-17T03:00:00Z");
    let newer_md = task_dir
        .join("reviews")
        .join(folder_name(13, &newer.id))
        .join("review.md");
    let text = std::fs::read_to_string(&newer_md).unwrap();
    assert_eq!(text.matches("open").count(), 1, "{text}");
    std::fs::write(&newer_md, text.replace("open", "frozen")).unwrap();
    let broken = task_dir.join("reviews/CR-14-abcd");
    std::fs::create_dir_all(&broken).unwrap();
    std::fs::write(broken.join("review.md"), "no header").unwrap();
    let store = FileStore::open(&task_dir).unwrap();
    let unreadable = store.unreadable().unwrap();
    let named: Vec<(&str, &str)> = unreadable
        .iter()
        .map(|u| (u.name.as_str(), u.reference.as_str()))
        .collect();
    assert_eq!(
        named,
        [
            (folder_name(13, &newer.id).as_str(), "CR-13"),
            ("CR-14-abcd", "CR-14")
        ]
    );
    assert!(unreadable[0].problem.contains("frozen"), "{unreadable:?}");
    assert_ne!(unreadable[1].problem, "");
    // The readable one is still listed; a store with none unreadable has none
    assert_eq!(store.list(&ReviewFilter::default()).unwrap().len(), 1);
    let empty = TestDir::new();
    let none = FileStore::open(&empty.path().join(".agentic-task-manager")).unwrap();
    assert_eq!(none.unreadable().unwrap(), Vec::new());
}

#[test]
fn a_review_folder_without_review_md_or_with_a_bad_round_is_reported() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(".agentic-task-manager");
    let reviews = task_dir.join("reviews");
    std::fs::create_dir_all(reviews.join("CR-1-aaaa")).unwrap();
    // A second round, as each review's `rounds/2.json` says it
    let second = |number: u32, title: &str, json: &str| {
        let planted = plant(&task_dir, number, title, "2026-11-17T03:00:00Z");
        let rounds = reviews
            .join(folder_name(number, &planted.id))
            .join("rounds");
        std::fs::write(rounds.join("2.json"), json).unwrap();
        planted
    };
    let round = |commit: &str, at: &str| {
        format!(r#"{{"commit":"{commit}","note":"","by":"a","at":"{at}","version":1}}"#)
    };
    let full = "c3".repeat(20);
    // Its commit not a full ID (ATM-659: it would reach git), its time not one, not JSON, neither a commit nor a diff
    let short = second(2, "Short commit", &round("abc", "2026-11-17T03:00:00Z"));
    let undated = second(5, "Undated round", &round(&full, "t"));
    let broken = second(3, "Broken round", "{");
    second(
        6,
        "No change",
        r#"{"note":"","by":"a","at":"2026-11-17T03:00:00Z","version":1}"#,
    );
    // Files there that aren't a round's are no round
    let fine = plant(&task_dir, 4, "Fine", "2026-11-17T03:00:00Z");
    let fine_rounds = reviews.join(folder_name(4, &fine.id)).join("rounds");
    std::fs::write(fine_rounds.join("3.diff"), "").unwrap();
    std::fs::write(fine_rounds.join("0.json"), "{").unwrap();
    std::fs::write(fine_rounds.join("notes.json"), "{").unwrap();
    let store = FileStore::open(&task_dir).unwrap();
    let listed: Vec<String> = store
        .list(&ReviewFilter::default())
        .unwrap()
        .into_iter()
        .map(|r| r.data().title.as_str().to_owned())
        .collect();
    assert_eq!(listed, ["Fine"]);
    let problems = store.problems().unwrap();
    assert_eq!(problems.len(), 5, "{problems:?}");
    let of = |planted: &ReviewHeader, says: &str| {
        let folder = folder_name(planted.number, &planted.id);
        problems
            .iter()
            .any(|p| p.starts_with(&format!("{folder}: ")) && p.contains(says))
    };
    assert!(of(&short, "isn't a commit's full ID"), "{problems:?}");
    assert!(of(&undated, "isn't a time"), "{problems:?}");
    assert!(of(&broken, "rounds/2.json"), "{problems:?}");
    assert!(
        problems.iter().any(|p| p.contains("has no review.md")),
        "{problems:?}"
    );
    assert!(
        problems
            .iter()
            .any(|p| p.contains("names no commit, and rounds/2.diff isn't there")),
        "{problems:?}"
    );
}

#[test]
fn rounds_are_read_in_their_numbers_order_not_the_folders() {
    let (_dir, mut store) = fresh();
    let id = keep(&mut store, &new_review("Rounds")).unwrap().id;
    for _ in 0..10 {
        let ReviewModel::Code(code) = store.review(&ReviewRef(id.0.clone())).unwrap() else {
            panic!("a code review");
        };
        let next = round_content(&code, &first_round()).unwrap();
        store.add_round(&id, next).unwrap();
    }
    let numbers: Vec<u32> = served(&store, &ReviewRef::numbered(1))
        .unwrap()
        .rounds
        .iter()
        .map(|r| r.number)
        .collect();
    assert_eq!(numbers, (1..=11).collect::<Vec<_>>());
}

#[test]
fn comments_md_lines_atm_cant_read_are_reported_and_kept_through_a_change() {
    let (dir, mut store) = fresh();
    let header = keep(&mut store, &new_review("Kept")).unwrap();
    let comments = dir
        .path()
        .join(".agentic-task-manager/reviews")
        .join(folder_name(1, &header.id))
        .join("comments.md");
    std::fs::write(&comments, "A note by hand.\n").unwrap();
    let problems = store.problems().unwrap();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].starts_with(&format!(
            "{}: comments.md line 1",
            folder_name(1, &header.id)
        )),
        "{problems:?}"
    );
    let review = store.review(&header.reference).unwrap();
    start_chain(
        &mut store,
        &review,
        &Anchor::default(),
        CommentKind::Remark,
        "Fine.",
        &hakan(),
    )
    .unwrap();
    let text = std::fs::read_to_string(&comments).unwrap();
    assert!(
        text.starts_with("A note by hand.\n") && text.contains("Fine."),
        "{text}"
    );
}

#[test]
fn the_counter_is_never_behind_the_folder_nor_the_folder_behind_the_counter() {
    let (dir, mut store) = fresh();
    let reviews = dir.path().join(".agentic-task-manager/reviews");
    std::fs::create_dir_all(&reviews).unwrap();
    // A counter ahead of the folders (a review made in another worktree): its number is taken
    std::fs::write(reviews.join("counter.json"), "{\"next_number\": 5}\n").unwrap();
    assert_eq!(keep(&mut store, &new_review("five")).unwrap().number, 5);
    // A counter that can't be read counts from the folders
    std::fs::write(reviews.join("counter.json"), "not json").unwrap();
    assert_eq!(keep(&mut store, &new_review("six")).unwrap().number, 6);
    let counter = std::fs::read_to_string(reviews.join("counter.json")).unwrap();
    assert!(counter.contains("\"next_number\":7"), "{counter}");
}

#[test]
fn outside_git_only_the_folders_own_reviews_are_listed_with_no_branch() {
    let dir = TestDir::new();
    let mut store = file_store(&dir.path().join(".agentic-task-manager"));
    keep(&mut store, &new_review("alone")).unwrap();
    let found = store.listed(&ReviewFilter::default()).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].branch, None);
    // No reviews folder yet: nothing, not an error
    let empty = TestDir::new();
    let none = FileStore::open(&empty.path().join(".agentic-task-manager")).unwrap();
    assert_eq!(none.listed(&ReviewFilter::default()).unwrap().len(), 0);
}

#[cfg(unix)]
#[test]
fn a_symlinked_task_folder_or_file_of_a_review_is_refused() {
    let dir = TestDir::new();
    let real = dir.path().join("real");
    std::fs::create_dir_all(&real).unwrap();
    let linked = dir.path().join(".agentic-task-manager");
    std::os::unix::fs::symlink(&real, &linked).unwrap();
    assert!(matches!(
        FileStore::open(&linked),
        Err(atm_common::Error::Refused(_))
    ));

    // A review whose review.md, or whose rounds folder, is a symlink: reported, not read
    let task_dir = dir.path().join("project/.agentic-task-manager");
    let outside = dir.path().join("outside.md");
    let header = plant(&task_dir, 1, "Linked file", "2026-11-17T03:00:00Z");
    let folder = task_dir.join("reviews").join(folder_name(1, &header.id));
    std::fs::rename(folder.join("review.md"), &outside).unwrap();
    std::os::unix::fs::symlink(&outside, folder.join("review.md")).unwrap();
    let rounds = plant(&task_dir, 2, "Linked rounds", "2026-11-17T03:00:00Z");
    let elsewhere = dir.path().join("rounds");
    let planted = task_dir
        .join("reviews")
        .join(folder_name(2, &rounds.id))
        .join("rounds");
    std::fs::rename(&planted, &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &planted).unwrap();
    let store = FileStore::open(&task_dir).unwrap();
    assert_eq!(store.list(&ReviewFilter::default()).unwrap().len(), 0);
    let problems = store.problems().unwrap();
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(
        problems.iter().all(|p| p.contains("symlink")),
        "{problems:?}"
    );
}
