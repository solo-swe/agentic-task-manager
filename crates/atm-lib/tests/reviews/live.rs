//! Live reviews (ADR-018 §4.7): the working copy against a baseline, its comments on their lines, and no approval.

use serde_json::json;

use crate::fixtures::{dir, git, live, project, reopen, review_page, task, tid};
use atm_lib::reviews::{ReviewStore, Status, Verdict};

/// ATM-607: a live review's page is told of the working copy's changes it shows, not of `.git/`, atm's task folder
/// or the files git ignores
#[test]
fn the_working_copy_is_watched_for_changes_a_live_review_shows() {
    use std::time::Duration;
    let dir = dir();
    git(&["init", "-q"], &dir.0);
    std::fs::write(dir.0.join(".gitignore"), "target/\n").unwrap();
    std::fs::create_dir_all(dir.0.join("target")).unwrap();
    let project = project(&dir.0, "claude:1");
    let (sent, received) = std::sync::mpsc::channel();
    let sent = std::sync::Mutex::new(sent);
    let subscription = atm_lib::reviews::subscribe_working_copy(
        &project,
        std::sync::Arc::new(move || {
            if let Ok(sent) = sent.lock() {
                let _ = sent.send(());
            }
        }),
    )
    .unwrap();
    // What was written just before the watch began (the .gitignore, git's own files) may still be told on Linux,
    // where the first events come late: let them pass, a few bursts at most (a watch waking itself, as reading
    // the ignore rules once did there, would never go quiet)
    std::thread::sleep(Duration::from_millis(300));
    let settled = (0..10).any(|_| received.recv_timeout(Duration::from_millis(600)).is_err());
    assert!(settled, "the watch never went quiet");
    let quiet = |what: &str| {
        assert!(
            received.recv_timeout(Duration::from_millis(1200)).is_err(),
            "{what}: nothing told"
        );
    };
    std::fs::write(dir.0.join("target/build.o"), "o").unwrap();
    quiet("an ignored file");
    std::fs::write(dir.0.join(".git/scratch"), "g").unwrap();
    quiet("a file in .git/");
    std::fs::write(dir.0.join(".agentic-task-manager/notes.txt"), "n").unwrap();
    quiet("atm's task folder");
    std::fs::write(dir.0.join("a.txt"), "a").unwrap();
    received
        .recv_timeout(Duration::from_secs(10))
        .expect("a file of the work: told");
    drop(subscription);
}

/// ATM-633 (docs/task-review-state-machine.md §5.2): the page says what its reader may do, the machine's answer:
/// Hakan reviews it; its rounds are the agent's
#[test]
fn a_live_reviews_page_says_what_its_reader_may_do_and_why_not() {
    let dir = dir();
    let (hakan, cr) = live(&dir.0);
    let can = review_page(&hakan, &cr, None, None).unwrap()["can"].clone();
    // Commented on and closed, never approved nor sent back (ATM-1123)
    assert_eq!(can["approve"]["ok"], json!(false), "{can}");
    assert!(
        can["approve"]["why"]
            .as_str()
            .is_some_and(|why| why.contains("never approved")),
        "{can}"
    );
    assert_eq!(can["comment"]["ok"], json!(true));
    assert_eq!(can["close"]["ok"], json!(true));
    assert_eq!(can["request_changes"]["ok"], json!(false));
    assert_eq!(can["round"]["ok"], json!(false));
    assert!(
        can["round"]["why"]
            .as_str()
            .is_some_and(|why| why.contains("can't have a round")),
        "{can}"
    );
}

/// ATM-723: each comment on the page says whether its reader may change it: their own comment or reply, not another's
/// and not a poke; nothing once the review has ended
#[test]
fn a_reviews_page_says_which_comments_its_reader_may_edit() {
    let dir = dir();
    let (mut hakan, cr) = live(&dir.0);
    let mut reviews = atm_lib::reviews::store(&hakan).unwrap();
    let anchor = atm_lib::reviews::Anchor::default();
    let mut rules = atm_lib::reviews::Reviews::new(&mut reviews);
    let mine = rules
        .comment(&cr, anchor, "Why?", &"Hakan".into())
        .unwrap()
        .comment;
    rules
        .reply(&cr, &mine, "Because.", &"claude:1".into())
        .unwrap();
    rules.poke(&cr, "Where are we?", &"Hakan".into()).unwrap();
    let editable = |project: &atm_lib::Project| {
        let page = review_page(project, &cr, None, None).unwrap();
        let mut seen = Vec::new();
        for chain in page["chains"].as_array().unwrap() {
            for comment in chain["comments"].as_array().unwrap() {
                seen.push((comment["body"].clone(), comment["editable"].clone()));
                for reply in comment["replies"].as_array().unwrap() {
                    seen.push((reply["body"].clone(), reply["editable"].clone()));
                }
            }
        }
        seen
    };
    assert_eq!(
        editable(&hakan),
        [
            (json!("Why?"), json!(true)),
            (json!("Because."), json!(false)),
            (json!("Where are we?"), json!(false)),
        ]
    );
    let agent = reopen(&dir.0, "claude:1");
    assert_eq!(editable(&agent)[1], (json!("Because."), json!(true)));
    // An ended review's comments are still their authors' to edit (ATM-1111)
    atm_lib::reviews::close(&mut hakan, &cr, "Not this way.", false).unwrap();
    assert_eq!(editable(&hakan)[0], (json!("Why?"), json!(true)));
}

/// ATM-1123 (ADR-018 §4.7): the page shows a live review's working copy against its baseline, as it is now and never
/// stored; a comment on it is made on no round and anchored to its line: by its text while it isn't committed, by its
/// blame origin once it is
#[test]
fn a_live_reviews_page_follows_the_working_copy_and_its_comments_follow_their_lines() {
    let dir = dir();
    let (hakan, cr) = live(&dir.0);
    let page = || review_page(&hakan, &cr, None, None).unwrap();
    // ATM-607: what its page now is made from: the same while nothing changes, another once a file is written
    let stamp = || atm_lib::review_pages::live_page_stamp(&hakan, &cr, None, None).unwrap();
    let before = stamp().expect("a live review's page now is tagged");
    assert_eq!(stamp(), Some(before.clone()));
    let first = page();
    assert_eq!(
        (first["view"]["round"].clone(), first["view"]["now"].clone()),
        (json!(1), json!(true))
    );
    assert_eq!(first["rounds"], json!([]));
    let patch = first["view"]["files"][0]["patch"].as_str().unwrap();
    assert!(patch.contains("+two"), "{patch}");
    std::fs::write(dir.0.join("a.txt"), "one\ntwo\nthree\n").unwrap();
    assert_ne!(stamp(), Some(before), "a file written: another tag");
    let changed = page();
    let patch = changed["view"]["files"][0]["patch"].as_str().unwrap();
    assert!(patch.contains("+three"), "{patch}");
    // On a line not committed: live, by its text; on a committed one: by its blame origin
    let on = |line: u32, quote: &str| atm_lib::review_requests::NewComment {
        path: Some("a.txt".into()),
        lines: Some((line, line)),
        side: atm_lib::reviews::Side::default(),
        quote: Some(quote.into()),
        round: Some(1),
        body: "Why?".into(),
    };
    atm_lib::review_requests::add_comment(&hakan, &cr, on(3, "three")).unwrap();
    atm_lib::review_requests::add_comment(&hakan, &cr, on(1, "one")).unwrap();
    let review = atm_lib::reviews::store(&hakan)
        .unwrap()
        .get_review(&cr)
        .unwrap();
    assert!(review.rounds.is_empty(), "nothing stored");
    let (live_line, committed) = (&review.chains[0].anchor, &review.chains[1].anchor);
    assert_eq!(
        (live_line.round, live_line.origin.is_none(), live_line.lines),
        (None, true, Some((3, 3)))
    );
    assert_eq!(committed.round, None);
    assert_eq!(committed.origin.as_ref().map(|o| o.line.get()), Some(1));
    // The page places both on the working copy's lines
    let chains = page()["chains"].clone();
    assert_eq!(chains.as_array().unwrap().len(), 2, "{chains}");
}

/// ATM-1123: a live review a person opens on an agent's work, in a real repository, is never approved: it takes no
/// round, and its task stays in progress, with no approval for done to find
#[test]
fn a_live_review_is_never_approved_and_finishes_no_task() {
    let dir = dir();
    let (mut hakan, cr) = live(&dir.0);
    std::fs::write(dir.0.join("a.txt"), "one\ntwo\nthree\n").unwrap();
    let refused =
        atm_lib::reviews::submit(&mut hakan, &cr, Verdict::Approve, None, None).unwrap_err();
    assert!(refused.to_string().contains("never approved"), "{refused}");
    let review = atm_lib::reviews::store(&hakan)
        .unwrap()
        .get_review(&cr)
        .unwrap();
    assert_eq!(
        (review.header.status, review.rounds.len()),
        (Status::Live, 0)
    );
    let mut agent = reopen(&dir.0, "claude:1");
    assert_eq!(
        atm_lib::reviews::apply_approval(&mut agent, &tid("T-1")).unwrap(),
        None
    );
    assert_eq!(task(&agent, "T-1")["status"], "in_progress");
}

// ATM-594: a provisional key (`~ATM-12` as people read it) in reviews
