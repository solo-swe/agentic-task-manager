use std::sync::Arc;
use std::time::Duration;

use atm_common::{Clock, FixedClock};
use serde_json::json;

use super::super::{
    ReviewEvent, WaitFor, WatchOptions, changed_from, inbox, reminder, unread_line, wait, watch,
    watch_state,
};
use crate::project::Project;
use crate::review_requests::{NewComment, add_comment};
use crate::reviews::test_support::{
    AGENT, HAKAN, as_actor, in_progress, new_review, project_at, remark_in, round, tasks,
};
use crate::reviews::{Actor, ReviewRef, Side, Status, Verdict, create, submit};
use crate::runtime::MemoryRuntime;
use atm_common::Instant;
use atm_common::test_dir::TestDir;

fn at(text: &str) -> Instant {
    Instant::parse(text).expect("a time")
}

fn cr1() -> ReviewRef {
    ReviewRef("CR-1".into())
}

fn comment(body: &str) -> NewComment {
    NewComment {
        path: None,
        lines: None,
        side: Side::New,
        quote: None,
        round: None,
        body: body.into(),
    }
}

fn reviewed(state: &TestDir) -> Project {
    reviewed_on_clock(state).0
}

fn reviewed_on_clock(state: &TestDir) -> (Project, Arc<FixedClock>) {
    let runtime = MemoryRuntime::default()
        .at_iso("2099-01-01T00:00:00Z")
        .with_state_dir(state.path());
    let clock = Arc::clone(runtime.clock());
    let mut p = project_at(&tasks(&[in_progress("T-1")]), &json!({}), AGENT, runtime);
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    (p, clock)
}

fn comments_meanwhile(p: &Project, clock: &FixedClock, by: &str, body: &str) {
    let given = p.review_store();
    let (by, body) = (by.to_string(), body.to_string());
    clock.meanwhile(move || {
        let mut held = given.lock().unwrap();
        remark_in(&mut *held, &cr1(), &body, &by);
    });
}

const LONG: Duration = Duration::from_secs(600);

fn commented(p: Project, body: &str) -> Project {
    let hakan = as_actor(p, HAKAN);
    add_comment(&hakan, &cr1(), comment(body)).unwrap();
    as_actor(hakan, AGENT)
}

fn the_agent() -> Actor {
    Actor::from(AGENT)
}

fn bodies(events: &[ReviewEvent]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|e| match e {
            ReviewEvent::Comment(c) => Some(c.body.as_str()),
            ReviewEvent::Decision(_) | ReviewEvent::Takeover(_) => None,
        })
        .collect()
}

#[test]
fn a_persons_comment_on_the_agents_work_is_unread_until_its_inbox_is_read() {
    let state = TestDir::new();
    let p = reviewed(&state);
    assert_eq!(inbox(&p, &the_agent(), false).unwrap(), []);
    let p = commented(p, "Why?");
    let unread = inbox(&p, &the_agent(), false).unwrap();
    assert_eq!(bodies(&unread), ["Why?"]);
    let ReviewEvent::Comment(heard) = &unread[0] else {
        panic!("{unread:?}")
    };
    assert_eq!(
        (
            heard.review.0.as_str(),
            heard.task.as_ref().map(ToString::to_string),
            &heard.author
        ),
        ("CR-1", Some("T-1".to_string()), &Actor::from(HAKAN))
    );
    assert_eq!(
        unread_line(&p, &the_agent()).as_deref(),
        Some(
            "1 unread about your work: CR-1 comment by Hakan. `atm review inbox` shows them (and marks them read)"
        )
    );
    assert_eq!(bodies(&inbox(&p, &the_agent(), true).unwrap()), ["Why?"]);
    assert_eq!(inbox(&p, &the_agent(), false).unwrap(), []);
    assert_eq!(unread_line(&p, &the_agent()), None);
}

#[test]
fn a_decision_on_the_agents_work_is_heard_after_the_words_that_came_with_it() {
    let state = TestDir::new();
    let p = reviewed(&state);
    inbox(&p, &the_agent(), true).unwrap();
    let mut hakan = as_actor(p, HAKAN);
    submit(
        &mut hakan,
        &cr1(),
        Verdict::RequestChanges,
        Some("Fix it."),
        None,
    )
    .unwrap();
    let agent = as_actor(hakan, AGENT);
    let unread = inbox(&agent, &the_agent(), true).unwrap();
    assert_eq!(unread.len(), 2, "{unread:?}");
    assert_eq!(bodies(&unread[..1]), ["Fix it."]);
    let ReviewEvent::Decision(decided) = &unread[1] else {
        panic!("{unread:?}")
    };
    assert_eq!(decided.decision, Status::ChangesRequested);
}

#[test]
fn a_person_has_no_unread_line_and_the_agents_own_comments_arent_news() {
    let state = TestDir::new();
    let p = commented(reviewed(&state), "Why?");
    let hakan = as_actor(p, HAKAN);
    assert_eq!(unread_line(&hakan, &Actor::from(HAKAN)), None);
    let agent = as_actor(hakan, AGENT);
    inbox(&agent, &the_agent(), true).unwrap();
    add_comment(&agent, &cr1(), comment("Mine.")).unwrap();
    assert_eq!(inbox(&agent, &the_agent(), false).unwrap(), []);
}

#[test]
fn a_comment_on_another_agents_work_isnt_news() {
    use crate::reviews::test_support::with_status;
    let state = TestDir::new();
    let runtime = MemoryRuntime::default()
        .at_iso("2099-01-01T00:00:00Z")
        .with_state_dir(state.path());
    let list = tasks(&[in_progress("T-1"), with_status("T-2", "in_review")]);
    let mut p = project_at(&list, &json!({}), AGENT, runtime);
    create(
        &mut p,
        new_review(&["T-2"], Status::Waiting, Some("claude:2")),
        &round("claude:2"),
    )
    .unwrap();
    inbox(&p, &the_agent(), true).unwrap();
    let p = commented(p, "Theirs?");
    assert_eq!(inbox(&p, &the_agent(), false).unwrap(), []);
}

#[test]
fn without_a_watch_running_the_agent_is_told_what_is_open_and_reminded_now_and_then() {
    let state = TestDir::new();
    let p = reviewed(&state);
    let now = watch_state(&p, &the_agent()).unwrap();
    assert_eq!(
        (now.running, now.open.clone()),
        (false, vec![ReviewRef("CR-1".to_string())])
    );
    let first = reminder(&p, &the_agent());
    assert!(
        first.len() == 1 && first[0].starts_with("you aren't watching your reviews (1 open: CR-1)"),
        "{first:?}"
    );
    assert_eq!(
        reminder(&p, &the_agent()),
        Vec::<String>::new(),
        "not again within ten minutes"
    );
    assert_eq!(
        reminder(&as_actor(p, HAKAN), &Actor::from(HAKAN)),
        Vec::<String>::new(),
        "a person isn't reminded"
    );
}

#[test]
fn a_wait_ends_at_once_on_a_decided_review_and_on_its_timeout_with_none() {
    let state = TestDir::new();
    let (p, clock) = reviewed_on_clock(&state);
    assert_eq!(
        wait(&p, &cr1(), WaitFor::Decision, LONG, &the_agent()).unwrap(),
        None
    );
    assert_eq!(
        clock.now(),
        at("2099-01-01T00:10:00Z"),
        "its whole time passed"
    );
    let mut hakan = as_actor(p, HAKAN);
    submit(&mut hakan, &cr1(), Verdict::Approve, None, None).unwrap();
    let decided = wait(&hakan, &cr1(), WaitFor::Decision, LONG, &the_agent())
        .unwrap()
        .unwrap();
    assert_eq!(decided.review.status, Status::Approved);
    assert!(
        wait(
            &hakan,
            &ReviewRef("CR-9".into()),
            WaitFor::Decision,
            Duration::ZERO,
            &the_agent()
        )
        .is_err()
    );
}

#[test]
fn a_wait_for_a_submission_ends_on_a_persons_comment_on_the_whole_review() {
    let state = TestDir::new();
    let (p, clock) = reviewed_on_clock(&state);
    comments_meanwhile(&p, &clock, HAKAN, "Looks fine.");
    let heard = wait(&p, &cr1(), WaitFor::Submitted, LONG, &the_agent())
        .unwrap()
        .unwrap();
    assert_eq!(heard.comments[0].body, "Looks fine.");
    assert_eq!(clock.now(), at("2099-01-01T00:00:00Z"), "told at once");
}

#[test]
fn a_wait_woken_by_another_change_waits_on_until_its_time() {
    let state = TestDir::new();
    let (p, clock) = reviewed_on_clock(&state);
    comments_meanwhile(&p, &clock, AGENT, "Mine.");
    comments_meanwhile(&p, &clock, HAKAN, "Not a decision.");
    assert_eq!(
        wait(&p, &cr1(), WaitFor::Decision, LONG, &the_agent()).unwrap(),
        None
    );
    assert_eq!(clock.now(), at("2099-01-01T00:10:00Z"));
}

fn version_of(p: &Project) -> atm_common::review::ReviewVersion {
    crate::reviews::store(p)
        .unwrap()
        .review(&cr1())
        .unwrap()
        .version()
}

fn told_of(
    p: &Project,
) -> (
    atm_common::subscription::Subscription,
    std::sync::mpsc::Receiver<()>,
) {
    let (sent, told) = std::sync::mpsc::channel();
    let subscription = crate::reviews::store(p)
        .unwrap()
        .subscribe(Arc::new(move || {
            let _ = sent.send(());
        }))
        .unwrap();
    (subscription, told)
}

#[test]
fn a_change_wait_without_a_version_or_from_another_answers_the_version_now_at_once() {
    let state = TestDir::new();
    let (p, clock) = reviewed_on_clock(&state);
    let (_watching, told) = told_of(&p);
    let now = version_of(&p);
    assert_eq!(
        changed_from(&p, &cr1(), None, &told, LONG).unwrap(),
        Some(now)
    );
    let other = atm_common::review::ReviewVersion::of_bytes(b"another");
    assert_eq!(
        changed_from(&p, &cr1(), Some(other), &told, LONG).unwrap(),
        Some(now)
    );
    assert_eq!(clock.now(), at("2099-01-01T00:00:00Z"), "no wait");
}

#[test]
fn a_change_wait_answers_the_new_version_once_the_review_changes() {
    let state = TestDir::new();
    let (p, clock) = reviewed_on_clock(&state);
    let (_watching, told) = told_of(&p);
    let before = version_of(&p);
    comments_meanwhile(&p, &clock, HAKAN, "Why?");
    let after = changed_from(&p, &cr1(), Some(before), &told, LONG)
        .unwrap()
        .unwrap();
    assert_ne!(after, before);
    assert_eq!(after, version_of(&p));
    assert_eq!(clock.now(), at("2099-01-01T00:00:00Z"), "told at once");
}

#[test]
fn a_change_wait_with_nothing_changed_ends_with_none_when_its_time_is_up() {
    let state = TestDir::new();
    let (p, clock) = reviewed_on_clock(&state);
    let (_watching, told) = told_of(&p);
    let now = version_of(&p);
    assert_eq!(
        changed_from(&p, &cr1(), Some(now), &told, LONG).unwrap(),
        None
    );
    assert_eq!(clock.now(), at("2099-01-01T00:10:00Z"));
    assert!(
        changed_from(&p, &ReviewRef("CR-9".into()), None, &told, LONG).is_err(),
        "no such review"
    );
}

#[test]
fn a_change_wait_woken_with_its_review_the_same_waits_on() {
    let state = TestDir::new();
    let (p, clock) = reviewed_on_clock(&state);
    let (sent, told) = std::sync::mpsc::channel();
    let now = version_of(&p);
    clock.meanwhile(move || {
        let _ = sent.send(());
    });
    assert_eq!(
        changed_from(&p, &cr1(), Some(now), &told, LONG).unwrap(),
        None
    );
    assert_eq!(clock.now(), at("2099-01-01T00:10:00Z"));
}

#[test]
fn a_watch_with_once_ends_after_the_look_that_told_and_marks_it_read() {
    let state = TestDir::new();
    let p = reviewed(&state);
    let (mut ready, mut heard) = (0, Vec::new());
    let options = WatchOptions {
        once: true,
        since: None,
    };
    let told = watch(
        &p,
        &the_agent(),
        LONG,
        &options,
        &mut || ready += 1,
        &mut |e| heard.push(e),
    )
    .unwrap();
    assert_eq!((told, ready), (0, 1));
    let p = commented(p, "Why?");
    let told = watch(&p, &the_agent(), LONG, &options, &mut || {}, &mut |e| {
        heard.push(e);
    })
    .unwrap();
    assert_eq!((told, bodies(&heard)), (1, vec!["Why?"]));
    assert_eq!(inbox(&p, &the_agent(), false).unwrap(), []);
}

#[test]
fn a_watch_since_a_time_tells_what_came_after_it() {
    let state = TestDir::new();
    let p = commented(reviewed(&state), "Why?");
    let since = WatchOptions {
        once: true,
        since: Some(at("2000-01-01T00:00:00Z")),
    };
    let mut heard = Vec::new();
    watch(&p, &the_agent(), LONG, &since, &mut || {}, &mut |e| {
        heard.push(e);
    })
    .unwrap();
    assert_eq!(bodies(&heard), ["Why?"]);
    let after = WatchOptions {
        once: true,
        since: Some(at("2100-01-01T00:00:00Z")),
    };
    let mut none = Vec::new();
    watch(
        &p,
        &the_agent(),
        Duration::ZERO,
        &after,
        &mut || {},
        &mut |e| none.push(e),
    )
    .unwrap();
    assert_eq!(bodies(&none), Vec::<&str>::new());
}

#[test]
fn a_watch_tells_a_comment_made_while_it_waits() {
    let state = TestDir::new();
    let (p, clock) = reviewed_on_clock(&state);
    let once = WatchOptions {
        once: true,
        since: None,
    };
    comments_meanwhile(&p, &clock, AGENT, "Mine.");
    clock.meanwhile(|| {});
    comments_meanwhile(&p, &clock, HAKAN, "Why?");
    let mut heard = Vec::new();
    let told = watch(&p, &the_agent(), LONG, &once, &mut || {}, &mut |e| {
        heard.push(e);
    })
    .unwrap();
    assert_eq!((told, bodies(&heard)), (1, vec!["Why?"]));
    assert_eq!(
        clock.now(),
        at("2099-01-01T00:00:05Z"),
        "one recheck's time"
    );
}

#[test]
fn a_watch_with_a_live_review_open_goes_on_without_a_working_copy_to_follow() {
    let state = TestDir::new();
    let (mut p, clock) = reviewed_on_clock(&state);
    crate::reviews::create_live(&mut p, crate::reviews::test_support::new_live(AGENT)).unwrap();
    comments_meanwhile(&p, &clock, HAKAN, "Why?");
    let once = WatchOptions {
        once: true,
        since: None,
    };
    let mut heard = Vec::new();
    let told = watch(&p, &the_agent(), LONG, &once, &mut || {}, &mut |e| {
        heard.push(e);
    })
    .unwrap();
    assert_eq!((told, bodies(&heard)), (1, vec!["Why?"]));
}

#[test]
fn a_watch_ends_once_its_shell_is_gone() {
    let state = TestDir::new();
    let runtime = MemoryRuntime::default()
        .at_iso("2099-01-01T00:00:00Z")
        .with_state_dir(state.path())
        .among(atm_common::FakeProcesses::default().run_from(4242));
    let (clock, processes) = (Arc::clone(runtime.clock()), Arc::clone(runtime.processes()));
    let mut p = project_at(&tasks(&[in_progress("T-1")]), &json!({}), AGENT, runtime);
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    clock.meanwhile(move || processes.orphaned_to(1));
    let told = watch(
        &p,
        &the_agent(),
        LONG,
        &WatchOptions::default(),
        &mut || {},
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(told, 0);
    assert_eq!(
        clock.now(),
        at("2099-01-01T00:00:05Z"),
        "one recheck's time"
    );
}

#[test]
fn a_watch_on_a_project_in_a_folder_reads_its_tasks_again() {
    let (state, dir) = (TestDir::new(), TestDir::new());
    let document = json!({"meta": {"review": "blocker"}, "tasks": [in_progress("T-1")]});
    dir.with_file(
        &format!("{}/tasks.json", atm_common::TASK_DIR),
        document.to_string(),
    );
    let runtime = MemoryRuntime::default()
        .at_iso("2099-01-01T00:00:00Z")
        .with_state_dir(state.path())
        .listing_folder("default", "p1", dir.path());
    let mut p = runtime.open("p1").with_actor(Some(AGENT.into()));
    let review = new_review(&["T-1"], Status::Waiting, Some(AGENT));
    let first = crate::reviews::test_support::round_of_changes(AGENT);
    create(&mut p, review, &first).unwrap();
    let p = commented(p, "Why?");
    let once = WatchOptions {
        once: true,
        since: Some(at("2000-01-01T00:00:00Z")),
    };
    let mut heard = Vec::new();
    watch(
        &p,
        &the_agent(),
        Duration::ZERO,
        &once,
        &mut || {},
        &mut |e| {
            heard.push(e);
        },
    )
    .unwrap();
    assert_eq!(bodies(&heard), ["Why?"]);
}

#[test]
fn a_watch_ends_with_the_error_of_reviews_it_cant_read() {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let state = TestDir::new();
    let reads = Arc::new(AtomicUsize::new(0));
    let mut reviews = atm_review::MockReviewStore::new();
    reviews
        .expect_subscribe()
        .returning(|_| Ok(atm_db::Subscription::merged([])));
    let counted = Arc::clone(&reads);
    reviews.expect_list().returning(move |filter| {
        if !filter.statuses.is_empty() || counted.fetch_add(1, Ordering::SeqCst) == 0 {
            Ok(Vec::new())
        } else {
            Err(atm_common::Error::failed("the reviews can't be read"))
        }
    });
    let tasks = atm_db::MemoryStore::new(Vec::new(), Vec::new(), &serde_json::Map::new()).unwrap();
    let p = MemoryRuntime::of(tasks)
        .with_state_dir(state.path())
        .with_reviews("p1", Arc::new(Mutex::new(reviews)))
        .open("p1");
    let error = watch(
        &p,
        &the_agent(),
        LONG,
        &WatchOptions::default(),
        &mut || {},
        &mut |_| {},
    )
    .unwrap_err();
    assert_eq!(error.to_string(), "the reviews can't be read");
}

#[test]
fn only_the_task_file_wakes_a_watch() {
    let folder = std::path::Path::new("p").join(atm_common::TASK_DIR);
    assert!(super::super::watch::is_task_file(&[
        folder.join(".lock"),
        folder.join(atm_common::TASKS_FILE)
    ]));
    assert!(!super::super::watch::is_task_file(&[folder.join(".lock")]));
}

#[test]
fn a_watch_ends_when_its_time_is_up() {
    let state = TestDir::new();
    let (p, clock) = reviewed_on_clock(&state);
    let told = watch(
        &p,
        &the_agent(),
        Duration::from_secs(12),
        &WatchOptions::default(),
        &mut || {},
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(told, 0);
    assert_eq!(clock.now(), at("2099-01-01T00:00:12Z"));
}
