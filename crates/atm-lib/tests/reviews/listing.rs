use serde_json::json;

use crate::fixtures::{dir, git, opening, project, reopen, round, task, waiting};
use atm_lib::Project;
use atm_lib::reviews::{ReviewRef, ReviewStore, Status, Verdict};

#[test]
fn a_projects_summary_counts_the_reviews_waiting_on_the_user_once() {
    let dir = dir();
    git(&["init", "-q"], &dir.0);
    git(&["config", "user.name", "Hakan"], &dir.0);
    let mut project = project(&dir.0, "claude:1");
    let summary = |p: &Project| serde_json::json!(atm_lib::summary::project_summary(p).unwrap());
    assert_eq!(summary(&project)["needs_you"]["code_reviews"], 0);
    let stamp = atm_lib::review_pages::reviews_stamp(&project);
    let cr = atm_lib::reviews::create(
        &mut project,
        opening("One", &["T-1"], Status::Waiting),
        &round(),
    )
    .unwrap()
    .reference;
    assert_ne!(atm_lib::review_pages::reviews_stamp(&project), stamp);
    let s = summary(&reopen(&dir.0, "claude:1"));
    assert_eq!(s["needs_you"]["code_reviews"], 1);
    assert_eq!(task(&project, "T-1")["status"], "in_review");
    assert_eq!(s["needs_you"]["review"], 0);
    let link = task(&project, "T-1")["code_reviews"][0]["id"].clone();
    assert_eq!(
        s["needs_you_reviews"],
        json!([{ "id": link, "reference": "CR-1", "title": "One", "why": "review", "in_active_sprint": true }])
    );
    let mut hakan = reopen(&dir.0, "Hakan");
    let mut reviews = atm_lib::reviews::store(&hakan).unwrap();
    let anchor = atm_lib::reviews::Anchor {
        round: Some(1),
        ..atm_lib::reviews::Anchor::default()
    };
    atm_lib::reviews::Reviews::new(&mut reviews)
        .comment(&cr, &anchor, "Fix it.", &"Hakan".into())
        .unwrap();
    atm_lib::reviews::submit(&mut hakan, &cr, Verdict::RequestChanges, None, None).unwrap();
    assert_eq!(summary(&hakan)["needs_you"]["code_reviews"], 0);
    let open = reviews
        .review(&cr)
        .unwrap()
        .open_comments()
        .next()
        .unwrap()
        .content
        .id
        .clone();
    atm_lib::reviews::Reviews::new(&mut reviews)
        .reply(&cr, &open, "Fixing.", &"claude:1".into())
        .unwrap();
    assert_eq!(summary(&hakan)["needs_you_reviews"][0]["why"], "answered");
}

#[test]
fn the_list_says_whether_each_review_has_ended() {
    let dir = dir();
    let mut project = project(&dir.0, "claude:1");
    waiting(&mut project, &["T-1"]).unwrap();
    let ended = |project: &atm_lib::Project| {
        atm_lib::review_pages::list_reviews(project, &atm_lib::review_pages::ReviewQuery::default())
            .unwrap()
            .reviews[0]
            .ended
    };
    assert!(!ended(&project));
    let mut hakan = reopen(&dir.0, "Hakan");
    atm_lib::reviews::close(&mut hakan, &ReviewRef("CR-1".into()), "Not this.", false).unwrap();
    assert!(ended(&hakan));
}

#[test]
fn the_list_reads_each_review_whole_from_its_own_working_copy() {
    let (main, other) = (dir(), dir());
    git(&["init", "-q", "-b", "main"], &main.0);
    let mut here = project(&main.0, "claude:1");
    git(&["add", "-A"], &main.0);
    git(&["commit", "-q", "-m", "tasks"], &main.0);
    let copy = other.0.join("wt");
    git(
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "side",
            copy.to_str().unwrap(),
        ],
        &main.0,
    );
    waiting(&mut here, &["T-1"]).unwrap();
    let mut there = reopen(&copy, "claude:1");
    let mut elsewhere = opening("Elsewhere", &["T-2"], Status::Waiting);
    elsewhere.data.summary = atm_review::code_review::Markdown::new("A walrus in the worktree.");
    let cr = atm_lib::reviews::create(&mut there, elsewhere, &round())
        .unwrap()
        .reference;
    let mut reviews = atm_lib::reviews::store(&there).unwrap();
    atm_lib::reviews::Reviews::new(&mut reviews)
        .comment(
            &cr,
            &atm_lib::reviews::Anchor {
                round: Some(1),
                ..atm_lib::reviews::Anchor::default()
            },
            "Why a walrus?",
            &"Hakan".into(),
        )
        .unwrap();
    let list = |q: &str| {
        atm_lib::review_pages::list_reviews(
            &here,
            &atm_lib::review_pages::ReviewQuery {
                q: q.into(),
                ..atm_lib::review_pages::ReviewQuery::default()
            },
        )
        .unwrap()
        .reviews
        .iter()
        .map(|r| json!([r.review.title, r.branch, r.chains, r.open]))
        .collect::<Vec<_>>()
    };
    let mut all = list("");
    all.sort_by_key(ToString::to_string);
    assert_eq!(
        all,
        vec![
            json!(["Elsewhere", "side", 1, 1]),
            json!(["The change", "main", 0, 0]),
        ]
    );
    assert_eq!(list("walrus why"), vec![json!(["Elsewhere", "side", 1, 1])]);
    assert_eq!(list("nowhere"), Vec::<serde_json::Value>::new());
}

#[test]
fn the_list_says_since_when_each_review_waits() {
    let dir = dir();
    let mut project = project(&dir.0, "claude:1");
    waiting(&mut project, &["T-1"]).unwrap();
    let cr = ReviewRef("CR-1".into());
    let listed = atm_lib::review_pages::list_reviews(
        &project,
        &atm_lib::review_pages::ReviewQuery::default(),
    )
    .unwrap();
    let first = atm_lib::reviews::read(&project, &cr).unwrap();
    assert_eq!(
        listed.reviews[0].waiting_since.as_ref(),
        Some(&first.rounds[0].at)
    );
    let mut reviews = atm_lib::reviews::store(&project).unwrap();
    atm_lib::reviews::Reviews::new(&mut reviews)
        .add_round(&cr, &round())
        .unwrap();
    let again = atm_lib::review_pages::list_reviews(
        &project,
        &atm_lib::review_pages::ReviewQuery::default(),
    )
    .unwrap();
    let second = atm_lib::reviews::read(&project, &cr).unwrap();
    assert_eq!(
        again.reviews[0].waiting_since.as_ref(),
        Some(&second.rounds[1].at),
        "its latest round"
    );
}
