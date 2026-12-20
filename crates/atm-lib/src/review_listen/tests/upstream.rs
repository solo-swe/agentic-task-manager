//! A watch looking upstream (ATM-1159): when a fetch is due, a fetch in the background telling the watch when it
//! ends, the open reviews whose files the fetched shared branch changed (each once per tip, none when this clone has
//! it all), and what of them the agent is told, marked upstream, a decision once.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use atm_common::{BranchName, ObjectId};
use atm_review::files::{comments_md, review_md};
use atm_review::folder::{COMMENTS_FILE, REVIEW_FILE, REVIEWS_DIR, folder_name_of};
use atm_review::memory::MemoryStore as Reviews;
use atm_vcs::fake::FakeRepository;
use atm_vcs::{Rev, Vcs};
use serde_json::json;

use super::super::upstream::{FETCH_EVERY, SharedBranch, fetch_due};
use super::super::watch::upstream_look;
use super::super::{Arrival, ReviewEvent};
use super::{at, by_hakan, review};
use crate::reviews::test_support::{
    AGENT, in_progress, new_review, project_keeping, project_on_keeping, tasks,
};
use crate::reviews::{Actor, Review, ReviewHeader, ReviewStore, Status, create};

const BRANCH: &str = "team/s1";

/// No review read from the shared branch
const NONE: [Review; 0] = [];

fn branch() -> BranchName {
    BranchName::parse(BRANCH).unwrap()
}

/// The file `name` of `header`'s review folder, from the repository's root
fn file(header: &ReviewHeader, name: &str) -> String {
    format!(
        ".agentic-task-manager/{REVIEWS_DIR}/{}/{name}",
        folder_name_of(header)
    )
}

/// `review`'s files: its header and summary, and its comments
fn files_of(review: &Review) -> [(String, Vec<u8>); 2] {
    let comments = comments_md::CommentsFile {
        chains: review.chains.clone(),
        unread: Vec::new(),
    };
    [
        (
            file(&review.header, REVIEW_FILE),
            review_md::write(&review.header, &review.summary)
                .unwrap()
                .into_bytes(),
        ),
        (
            file(&review.header, COMMENTS_FILE),
            comments_md::write(&comments).into_bytes(),
        ),
    ]
}

/// A clone at `ours` (its reviews as `here` has them), whose origin's shared branch is one commit on, `theirs`, where
/// the reviews are as `there` has them. HEAD stays at `ours`.
fn clone_behind(here: &[&Review], there: &[&Review]) -> (FakeRepository, ObjectId, ObjectId) {
    let mut repo = FakeRepository::default();
    repo.remote = Some("git@example.com:team/repo.git".into());
    let written = |reviews: &[&Review]| -> Vec<(String, Vec<u8>)> {
        reviews.iter().flat_map(|r| files_of(r)).collect()
    };
    let as_changes = |files: &[(String, Vec<u8>)]| -> Vec<(String, Option<Vec<u8>>)> {
        files
            .iter()
            .map(|(p, d)| (p.clone(), Some(d.clone())))
            .collect()
    };
    let commit = |repo: &mut FakeRepository, name: &str, files: &[(String, Option<Vec<u8>>)]| {
        let refs: Vec<(&str, Option<&[u8]>)> = files
            .iter()
            .map(|(p, d)| (p.as_str(), d.as_deref()))
            .collect();
        repo.commit_on_head(name, name, &refs)
    };
    let ours = commit(&mut repo, "ours", &as_changes(&written(here)));
    let theirs = commit(&mut repo, "theirs", &as_changes(&written(there)));
    repo.origin_branches.insert(BRANCH.into(), theirs.clone());
    repo.head = Some(ours.clone());
    (repo, ours, theirs)
}

/// Hakan's words on the whole review, open, as `comments.md` keeps a chain's first comment
fn hakan_says(body: &str) -> Vec<crate::reviews::Chain> {
    let mut words = by_hakan(None, body);
    words.comments[0].resolved = Some(false);
    vec![words]
}

/// CR-1 as this clone has it, waiting; as the shared branch has it, approved with Hakan's words; CR-2 the same on both
fn reviews_both_ways() -> (Review, Review, Review) {
    let mut waiting = review(Status::Waiting, &["T-1"]);
    waiting.header.id = atm_review::model::ReviewId("0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f0001".into());
    let mut approved = waiting.clone();
    approved.header.status = Status::Approved;
    approved.header.updated = at("2026-05-01T09:00:00Z");
    approved.chains = hakan_says("Good.");
    let mut other = review(Status::Waiting, &["T-2"]);
    other.header.id = atm_review::model::ReviewId("0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f0002".into());
    other.header.number = 2;
    other.header.reference = atm_review::model::ReviewRef("CR-2".into());
    (waiting, approved, other)
}

#[test]
fn a_fetch_is_due_at_once_then_every_five_minutes() {
    let start = at("2026-05-01T08:00:00Z");
    let later = |seconds: u64| start + Duration::from_secs(seconds);
    assert!(fetch_due(None, start), "the first at once");
    assert!(!fetch_due(Some(start), start));
    assert!(!fetch_due(Some(start), later(FETCH_EVERY.as_secs() - 1)));
    assert!(fetch_due(Some(start), later(FETCH_EVERY.as_secs())));
    assert!(fetch_due(Some(later(60)), start), "the clock went back");
}

#[test]
fn the_reviews_the_fetched_branch_changed_are_read_as_it_has_them_once_per_tip() {
    let (waiting, approved, other) = reviews_both_ways();
    let (repo, _, theirs) = clone_behind(&[&waiting, &other], &[&approved, &other]);
    let vcs: Vcs = repo.handle();
    let mut shared = SharedBranch::on(vcs.clone(), branch());
    let open = [waiting.clone(), other.clone()];
    assert_eq!(shared.changed(&open), NONE, "nothing fetched yet");
    vcs.fetch_branch(&branch()).unwrap();
    assert_eq!(vcs.resolve(&Rev::remote_branch(&branch())), Some(theirs));
    let read = shared.changed(&open);
    assert_eq!(read.len(), 1, "CR-2 is the same there");
    assert_eq!(read[0].header.reference, waiting.header.reference);
    assert_eq!(read[0].header.status, Status::Approved);
    assert_eq!(read[0].chains, approved.chains);
    assert_eq!(shared.changed(&open), NONE, "read once per tip");
    // An ended review isn't read: nothing a watch tells comes of it
    let mut closed = waiting.clone();
    closed.header.status = Status::Closed;
    let mut again = SharedBranch::on(vcs, branch());
    assert_eq!(again.changed(&[closed]), NONE);
}

#[test]
fn a_clone_that_has_the_branch_all_reads_nothing_and_one_without_origin_fetches_nothing() {
    let (waiting, approved, _) = reviews_both_ways();
    let (mut repo, _, theirs) = clone_behind(&[&waiting], &[&approved]);
    repo.head = Some(theirs);
    let vcs = repo.handle();
    vcs.fetch_branch(&branch()).unwrap();
    let mut shared = SharedBranch::on(vcs, branch());
    assert_eq!(
        shared.changed(std::slice::from_ref(&waiting)),
        NONE,
        "pulled already"
    );
    let lonely = FakeRepository::default().handle();
    assert!(lonely.fetch_branch(&branch()).is_err());
    let unknown = clone_behind(&[&waiting], &[&approved]).0.handle();
    assert!(
        unknown
            .fetch_branch(&BranchName::parse("other").unwrap())
            .is_err()
    );
}

#[test]
fn a_due_fetch_runs_in_the_background_and_tells_the_watch_when_it_ends_whatever_came_of_it() {
    let (waiting, approved, _) = reviews_both_ways();
    let (repo, _, _) = clone_behind(&[&waiting], &[&approved]);
    let mut shared = SharedBranch::on(repo.handle(), branch());
    let (told, heard) = channel();
    let now = at("2026-05-01T08:00:00Z");
    shared.fetch_when_due(now, &told);
    heard.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(
        shared.changed(std::slice::from_ref(&waiting)).len(),
        1,
        "fetched"
    );
    // Not due again yet: no fetch, nothing told
    shared.fetch_when_due(now, &told);
    assert!(heard.recv_timeout(Duration::from_millis(100)).is_err());
    // A fetch that fails tells it too
    let mut failing = SharedBranch::on(FakeRepository::default().handle(), branch());
    failing.fetch_when_due(now, &told);
    heard.recv_timeout(Duration::from_secs(10)).unwrap();
}

#[test]
fn what_the_shared_branch_says_of_the_agents_work_is_told_marked_upstream_a_decision_once() {
    let list = tasks(&[in_progress("T-1")]);
    let reviews: Arc<Mutex<dyn ReviewStore + Send>> = Arc::new(Mutex::new(Reviews::new()));
    // The agent's review of its task, waiting here
    let mut first = project_keeping(&list, AGENT, Arc::clone(&reviews));
    create(
        &mut first,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
    )
    .unwrap();
    let local = reviews
        .lock()
        .unwrap()
        .get_review(&atm_review::model::ReviewRef("CR-1".into()))
        .unwrap();
    // Sent back on the shared branch, with Hakan's words (an approval's words are passed over, here as upstream)
    let mut there = local.clone();
    there.header.status = Status::ChangesRequested;
    there.header.updated = at("2026-05-01T09:00:00Z");
    there.chains = hakan_says("Not yet.");
    let (repo, _, _) = clone_behind(&[&local], &[&there]);
    let vcs = repo.handle();
    vcs.fetch_branch(&branch()).unwrap();
    let project = project_on_keeping(&list, AGENT, vcs.clone(), Arc::clone(&reviews));
    let no_review: [ReviewEvent; 0] = [];
    let store = crate::reviews::store(&project).unwrap();
    assert!(
        SharedBranch::of(&project).is_none(),
        "a project whose workflow doesn't share its branch looks at this clone only"
    );
    let me = Actor::from(AGENT);
    let (mut seen, mut statuses) = (HashSet::new(), HashMap::new());
    let mut shared = SharedBranch::on(vcs, branch());
    let heard = upstream_look(
        &project,
        None,
        &me,
        &*store,
        &mut shared,
        &mut seen,
        &mut statuses,
    )
    .unwrap();
    assert_eq!(heard.len(), 2, "{heard:?}");
    let ReviewEvent::Comment(words) = &heard[0] else {
        panic!("words first: {heard:?}")
    };
    assert_eq!(words.body, "Not yet.");
    assert_eq!(words.arrival, Arrival::Upstream);
    assert!(
        words.line().ends_with("Not yet. (upstream: pull first)"),
        "{}",
        words.line()
    );
    assert_eq!(
        serde_json::to_value(words).unwrap()["upstream"],
        json!(true)
    );
    let decision = serde_json::to_value(&heard[1]).unwrap();
    assert_eq!(decision["decision"], json!("changes_requested"));
    assert_eq!(decision["upstream"], json!(true));
    assert!(
        heard[1]
            .line()
            .ends_with("changes requested (upstream: pull first)")
    );
    // Read once per tip; and once the tip moves on, the same decision isn't told again (its words are seen already)
    let none = upstream_look(
        &project,
        None,
        &me,
        &*store,
        &mut shared,
        &mut seen,
        &mut statuses,
    )
    .unwrap();
    assert_eq!(none, no_review);
    assert!(!shared.tells(&heard[1]), "a decision once");
    assert!(shared.tells(&heard[0]), "anything else as heard");
    // Told here, a decision isn't marked
    let here = serde_json::to_value(ReviewEvent::Decision(super::super::HeardDecision::of(
        &there.header,
        None,
    )))
    .unwrap();
    assert!(here.get("upstream").is_none());
}
