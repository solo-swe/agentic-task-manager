use atm_lib::lifecycle::{Event, check};
use atm_lib::reviews::{ReviewRef, ReviewStore, Status, Verdict};
use atm_lib::state::StatusCommand;

use crate::fixtures::{
    dir, keyed, lapse, open_review, project, renumber, reopen, round, task, tid,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scene {
    Draft,
    Waiting,
    SentBack,
    TakenBack,
    Lapsed,
    Approved,
    Closed,
}

const SCENES: [Scene; 7] = [
    Scene::Draft,
    Scene::Waiting,
    Scene::SentBack,
    Scene::TakenBack,
    Scene::Lapsed,
    Scene::Approved,
    Scene::Closed,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TableEvent {
    Round,
    Approve,
    RequestChanges,
    Comment,
    Close,
    CloseRejecting,
    Reopen,
}

const EVENTS: [TableEvent; 7] = [
    TableEvent::Round,
    TableEvent::Approve,
    TableEvent::RequestChanges,
    TableEvent::Comment,
    TableEvent::Close,
    TableEvent::CloseRejecting,
    TableEvent::Reopen,
];

#[derive(Debug, Clone, Copy)]
enum Expectation {
    Moves(Option<Status>, &'static str),
    Refused(&'static str),
}

use Expectation::{Moves, Refused};
use Scene::{Approved, Closed, Draft, Lapsed, SentBack, TakenBack, Waiting};
use TableEvent::{Approve, Close, CloseRejecting, Comment, Reopen, RequestChanges, Round};

const ROWS: &[(Scene, TableEvent, Expectation)] = &[
    (Draft, Round, Moves(None, "in_progress")),
    (Draft, Approve, Refused("it can't be approved")),
    (Draft, RequestChanges, Refused("it can't be sent back")),
    (Draft, Comment, Moves(None, "in_progress")),
    (Draft, Close, Moves(Some(Status::Closed), "in_progress")),
    (
        Draft,
        CloseRejecting,
        Moves(Some(Status::Closed), "in_progress"),
    ),
    (Waiting, Round, Moves(None, "in_review/waiting")),
    (
        Waiting,
        Approve,
        Moves(Some(Status::Approved), "in_review/approved"),
    ),
    (
        Waiting,
        RequestChanges,
        Moves(
            Some(Status::ChangesRequested),
            "in_review/changes_requested",
        ),
    ),
    (Waiting, Comment, Moves(None, "in_review/waiting")),
    (
        Waiting,
        Close,
        Moves(Some(Status::Closed), "in_review/waiting"),
    ),
    (
        Waiting,
        CloseRejecting,
        Moves(Some(Status::Closed), "in_review/rejected"),
    ),
    (
        SentBack,
        Round,
        Moves(Some(Status::Waiting), "in_review/waiting"),
    ),
    (
        SentBack,
        Approve,
        Moves(Some(Status::Approved), "in_review/approved"),
    ),
    (SentBack, RequestChanges, Refused("it can't be sent back")),
    (
        SentBack,
        Comment,
        Moves(None, "in_review/changes_requested"),
    ),
    (
        SentBack,
        Close,
        Moves(Some(Status::Closed), "in_review/changes_requested"),
    ),
    (
        SentBack,
        CloseRejecting,
        Moves(Some(Status::Closed), "in_review/rejected"),
    ),
    (
        TakenBack,
        Round,
        Moves(Some(Status::Waiting), "in_review/waiting"),
    ),
    (
        TakenBack,
        Approve,
        Moves(Some(Status::Approved), "in_progress"),
    ),
    (TakenBack, RequestChanges, Refused("it can't be sent back")),
    (TakenBack, Comment, Moves(None, "in_progress")),
    (TakenBack, Close, Moves(Some(Status::Closed), "in_progress")),
    (
        TakenBack,
        CloseRejecting,
        Moves(Some(Status::Closed), "in_progress"),
    ),
    (
        Lapsed,
        Round,
        Moves(Some(Status::Waiting), "in_review/waiting"),
    ),
    (Lapsed, Approve, Moves(Some(Status::Approved), "todo")),
    (Lapsed, RequestChanges, Refused("it can't be sent back")),
    (Lapsed, Comment, Moves(None, "todo")),
    (Lapsed, Close, Moves(Some(Status::Closed), "todo")),
    (Lapsed, CloseRejecting, Moves(Some(Status::Closed), "todo")),
    (Draft, Reopen, Refused("it can't be reopened")),
    (Waiting, Reopen, Refused("it can't be reopened")),
    (SentBack, Reopen, Refused("it can't be reopened")),
    (TakenBack, Reopen, Refused("it can't be reopened")),
    (Lapsed, Reopen, Refused("it can't be reopened")),
    (
        Approved,
        Round,
        Moves(Some(Status::Waiting), "in_review/waiting"),
    ),
    (
        Approved,
        Reopen,
        Moves(Some(Status::Waiting), "in_review/waiting"),
    ),
    (
        Closed,
        Reopen,
        Moves(Some(Status::Waiting), "in_review/waiting"),
    ),
    (Approved, Approve, Refused("it can't be submitted on")),
    (
        Approved,
        RequestChanges,
        Refused("it can't be submitted on"),
    ),
    (Approved, Comment, Refused("it can't be submitted on")),
    (Approved, Close, Refused("it can't be closed")),
    (Approved, CloseRejecting, Refused("it can't be closed")),
    (
        Closed,
        Round,
        Moves(Some(Status::Waiting), "in_review/waiting"),
    ),
    (Closed, Approve, Refused("it can't be submitted on")),
    (Closed, RequestChanges, Refused("it can't be submitted on")),
    (Closed, Comment, Refused("it can't be submitted on")),
    (Closed, Close, Refused("it can't be closed")),
    (Closed, CloseRejecting, Refused("it can't be closed")),
];

fn build(scene: Scene, root: &std::path::Path) -> ReviewRef {
    let mut agent = project(root, "claude:1");
    if scene == Draft {
        let draft = crate::fixtures::opening("The change", &["T-1"], Status::Draft);
        let header = atm_lib::reviews::create(&mut agent, draft, &round()).unwrap();
        return header.reference;
    }
    let reference = open_review(&mut agent, &["T-1"]).reference;
    let mut hakan = reopen(root, "Hakan");
    let decide = |hakan: &mut atm_lib::Project, verdict| {
        atm_lib::reviews::submit(hakan, &reference, verdict, None, None).unwrap();
    };
    match scene {
        Draft | Waiting => {}
        SentBack | TakenBack | Lapsed => decide(&mut hakan, Verdict::RequestChanges),
        Approved => decide(&mut hakan, Verdict::Approve),
        Closed => atm_lib::reviews::close(&mut hakan, &reference, "Not now.", false).unwrap(),
    }
    if matches!(scene, TakenBack | Lapsed) {
        let mut agent = reopen(root, "claude:1");
        atm_lib::changes::change_task_status(&mut agent, &StatusCommand::Start, &tid("T-1"), None)
            .unwrap();
        if scene == Lapsed {
            lapse(&mut agent, "T-1");
        }
    }
    reference
}

fn by(happens: TableEvent) -> &'static str {
    if happens == Round {
        "claude:1"
    } else {
        "Hakan"
    }
}

fn event(happens: TableEvent) -> Event<'static> {
    let submit = |verdict| Event::Submit {
        verdict,
        overriding: None,
        also_open: &[],
    };
    match happens {
        Round => Event::Round,
        Approve => submit(Verdict::Approve),
        RequestChanges => submit(Verdict::RequestChanges),
        Comment => submit(Verdict::Comment),
        Close => Event::Close { reject: false },
        CloseRejecting => Event::Close { reject: true },
        Reopen => Event::Reopen,
    }
}

fn apply(
    happens: TableEvent,
    root: &std::path::Path,
    reference: &ReviewRef,
) -> atm_common::Result<()> {
    let mut project = reopen(root, by(happens));
    let submit = |project: &mut atm_lib::Project, verdict| {
        atm_lib::reviews::submit(project, reference, verdict, Some("Words."), None)
    };
    match happens {
        Round => atm_lib::reviews::add_round(&mut project, reference, &round()).map(|_| ()),
        Approve => submit(&mut project, Verdict::Approve),
        RequestChanges => submit(&mut project, Verdict::RequestChanges),
        Comment => submit(&mut project, Verdict::Comment),
        Close => atm_lib::reviews::close(&mut project, reference, "Done.", false),
        CloseRejecting => atm_lib::reviews::close(&mut project, reference, "Done.", true),
        Reopen => atm_lib::reviews::reopen(&mut project, reference, "Another look."),
    }
}

fn standing(root: &std::path::Path) -> String {
    let t = task(&reopen(root, "claude:1"), "T-1");
    let status = t["status"].as_str().unwrap_or_default();
    match t["review_state"].as_str() {
        Some(state) if status == "in_review" => format!("{status}/{state}"),
        _ => status.to_string(),
    }
}

fn status_of(root: &std::path::Path, reference: &ReviewRef) -> Status {
    let project = reopen(root, "Hakan");
    atm_lib::reviews::store(&project)
        .unwrap()
        .review(reference)
        .unwrap()
        .data()
        .status
}

#[test]
fn every_scene_and_event_has_its_row_once() {
    for scene in SCENES {
        for happens in EVENTS {
            let rows = ROWS
                .iter()
                .filter(|(s, h, _)| *s == scene && *h == happens)
                .count();
            assert_eq!(rows, 1, "{scene:?} × {happens:?}: {rows} rows");
        }
    }
    assert_eq!(ROWS.len(), SCENES.len() * EVENTS.len());
}

fn differences(scene: Scene, happens: TableEvent, expect: Expectation) -> Vec<String> {
    let dir = dir();
    let reference = build(scene, &dir.0);
    let before = (status_of(&dir.0, &reference), standing(&dir.0));
    let asked = reopen(&dir.0, by(happens));
    let review = atm_lib::reviews::store(&asked)
        .unwrap()
        .review(&reference)
        .unwrap();
    let checked = check(&asked, &review, &event(happens), &by(happens).into());
    let applied = apply(happens, &dir.0, &reference);
    let after = (status_of(&dir.0, &reference), standing(&dir.0));
    let mut found = Vec::new();
    match expect {
        Moves(next, task_after) => {
            match &checked {
                Ok(outcome) if outcome.review != next => {
                    found.push(format!("check says {:?}, not {next:?}", outcome.review));
                }
                Err(e) => found.push(format!("check refused: {e}")),
                Ok(_) => {}
            }
            if let Err(e) = &applied {
                found.push(format!("the command refused: {e}"));
            }
            let wanted = (next.unwrap_or(before.0), task_after.to_string());
            if after != wanted {
                found.push(format!("left {after:?}, not {wanted:?}"));
            }
        }
        Refused(words) => {
            match &checked {
                Ok(_) => found.push("check allowed it".into()),
                Err(e) if !e.to_string().contains(words) => {
                    found.push(format!("check refused: {e}"));
                }
                Err(_) => {}
            }
            match &applied {
                Ok(()) => found.push("the command ran".into()),
                Err(e) if !e.to_string().contains(words) => {
                    found.push(format!("the command refused: {e}"));
                }
                Err(_) => {}
            }
            if after != before {
                found.push(format!("written though refused: {before:?} → {after:?}"));
            }
        }
    }
    found
}

#[test]
fn each_row_is_what_check_answers_and_what_the_command_leaves() {
    let wrong: Vec<String> = ROWS
        .iter()
        .flat_map(|&(scene, happens, expect)| {
            differences(scene, happens, expect)
                .into_iter()
                .map(move |d| format!("{scene:?} × {happens:?}: {d}"))
        })
        .collect();
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn the_bugs_are_rows_too() {
    let dir = dir();
    let mut agent = keyed(&dir.0, "claude:1");
    let reference = open_review(&mut agent, &["ATM-11"]).reference;
    let final_task = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8011";
    renumber(&mut agent, final_task, 14);
    let mut hakan = reopen(&dir.0, "Hakan");
    atm_lib::reviews::submit(&mut hakan, &reference, Verdict::Approve, None, None).unwrap();
    assert_eq!(
        task(&hakan, final_task)["review_state"],
        "approved",
        "ATM-630"
    );
    assert_eq!(task(&hakan, final_task)["number"], 14, "ATM-630");

    let dir = crate::fixtures::dir();
    let mut agent = project(&dir.0, "claude:1");
    lapse_now(&mut agent);
    open_review(&mut agent, &["T-1"]);
    assert_eq!(standing(&dir.0), "in_review/waiting", "ATM-631");
}

fn lapse_now(agent: &mut atm_lib::Project) {
    let fail = StatusCommand::Fail {
        reason: Some("to start it with a claim".try_into().unwrap()),
    };
    atm_lib::changes::change_task_status(agent, &fail, &tid("T-1"), None).unwrap();
    atm_lib::changes::change_task_status(agent, &StatusCommand::Start, &tid("T-1"), None).unwrap();
    lapse(agent, "T-1");
}
