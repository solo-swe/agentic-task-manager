//! The review commands, on the in-memory stores: what opening, a round, a summary, a decision, closing and the tasks
//! named do to the review and to each task it names, and that a refusal writes nothing.

use std::sync::Arc;
use std::time::Duration;

use serde_json::json;

use super::super::test_support::{
    AGENT, HAKAN, LATER, NOW, as_actor, at_commit, claim, has_review, in_progress, new_live,
    new_review, notes, project, project_at, review, round, task, tasks, tid, with_status,
};
use super::{
    add_round, check_decision, close, create, create_live, edit_summary, set_tasks, submit,
};
use crate::project::Project;
use crate::reviews::{Actor, ReviewRef, Status, Verdict};
use crate::runtime::MemoryRuntime;
use crate::state::Command;
use crate::state::test_support::plain;

mod following;
mod taking;

fn cr1() -> ReviewRef {
    ReviewRef("CR-1".into())
}

/// T-1 and T-2 in progress, the agent's; CR-1 of T-1 open, by the agent
fn opened() -> Project {
    let mut p = project(&tasks(&[in_progress("T-1"), in_progress("T-2")]), AGENT);
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    p
}

#[test]
fn an_agents_open_review_links_its_tasks_and_puts_them_in_review() {
    let p = opened();
    let header = review(&p, "CR-1").header;
    assert_eq!(
        (header.tasks, header.status),
        (
            vec![atm_common::TaskHandle::parse("T-1").unwrap()],
            Status::Waiting
        )
    );
    let t = task(&p, "T-1");
    assert_eq!(
        (t["status"].as_str(), t["review_state"].as_str()),
        (Some("in_review"), Some("waiting"))
    );
    assert_eq!(
        t["code_reviews"],
        json!([{"id": header.id.0, "ref": "CR-1"}])
    );
    assert!(
        notes(&p, "T-1").contains(&"CR-1: The change".to_string()),
        "{:?}",
        notes(&p, "T-1")
    );
    // The task it doesn't name is left alone
    assert_eq!(task(&p, "T-2")["status"], "in_progress");
}

#[test]
fn a_draft_links_its_tasks_and_leaves_them_as_they_are() {
    let mut p = project(&tasks(&[in_progress("T-1")]), AGENT);
    create(
        &mut p,
        new_review(&["T-1"], Status::Draft, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    let t = task(&p, "T-1");
    assert_eq!(t["status"], "in_progress");
    assert_eq!(t["code_reviews"][0]["ref"], "CR-1");
}

#[test]
fn a_persons_review_puts_the_tasks_in_progress_in_review_and_links_the_rest_as_they_are() {
    let mut p = project(
        &tasks(&[in_progress("T-1"), with_status("T-2", "todo")]),
        HAKAN,
    );
    create(
        &mut p,
        new_review(&["T-1", "T-2"], Status::Waiting, Some(HAKAN)),
        &round(HAKAN),
    )
    .unwrap();
    assert_eq!(task(&p, "T-1")["status"], "in_review");
    let t2 = task(&p, "T-2");
    assert_eq!(
        (t2["status"].as_str(), &t2["code_reviews"][0]["ref"]),
        (Some("todo"), &json!("CR-1"))
    );
}

/// ATM-1123: a live review is opened with no round and no task: its tasks are left as they are, and a person opening
/// one reviews it, the working copy the agent's at work in it, here none (a project with no folder has no copy)
#[test]
fn a_live_review_opens_with_no_round_or_task_and_the_person_opening_it_reviews_it() {
    let mut p = project(&tasks(&[in_progress("T-1")]), HAKAN);
    let header = create_live(&mut p, new_live(HAKAN)).unwrap();
    assert_eq!(
        (header.status, header.author, header.reviewers),
        (Status::Live, None, vec![Actor::from(HAKAN)])
    );
    let opened = review(&p, "CR-1");
    assert!(opened.rounds.is_empty() && opened.header.tasks.is_empty());
    assert_eq!(task(&p, "T-1")["status"], "in_progress");
    assert_eq!(task(&p, "T-1").get("code_reviews"), None);
    // An agent's is its own, its reviewers as it named them
    let mut p = project(&tasks(&[]), AGENT);
    let header = create_live(&mut p, new_live(AGENT)).unwrap();
    assert_eq!(
        (header.author, header.reviewers),
        (Some(Actor::from(AGENT)), Vec::new())
    );
    // An untitled one is refused, and nothing written
    let mut untitled = new_live(AGENT);
    untitled.data.title = atm_review::code_review::ReviewTitle::new(" ");
    assert!(create_live(&mut p, untitled).is_err());
    assert!(!has_review(&p, "CR-2"));
}

#[test]
fn an_unknown_task_or_one_that_cant_go_in_review_refuses_the_review_and_writes_nothing() {
    let mut p = project(
        &tasks(&[in_progress("T-1"), with_status("T-2", "blocked")]),
        AGENT,
    );
    assert_eq!(
        create(
            &mut p,
            new_review(&["T-1", "T-9"], Status::Waiting, Some(AGENT)),
            &round(AGENT)
        )
        .unwrap_err()
        .to_string(),
        "no task T-9"
    );
    let blocked = create(
        &mut p,
        new_review(&["T-1", "T-2"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap_err();
    assert!(blocked.to_string().contains("it is blocked"), "{blocked}");
    assert!(!has_review(&p, "CR-1"));
    assert_eq!(task(&p, "T-1")["status"], "in_progress");
    assert_eq!(task(&p, "T-1").get("code_reviews"), None);
}

#[test]
fn opening_a_review_takes_back_the_authors_task_its_lapse_sent_to_to_do() {
    let runtime = MemoryRuntime::default().at_iso(NOW);
    let clock = Arc::clone(runtime.clock());
    let mut p = project_at(
        &tasks(&[with_status("T-1", "todo")]),
        &json!({}),
        AGENT,
        runtime,
    );
    crate::changes::change_task_status(&mut p, &plain(Command::Start), &tid("T-1"), None).unwrap();
    clock.advance(Duration::from_hours(3));
    crate::claims::expire_claims(&mut p).unwrap();
    assert_eq!(task(&p, "T-1")["status"], "todo");
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    assert_eq!(task(&p, "T-1")["status"], "in_review");
    assert!(
        notes(&p, "T-1")
            .iter()
            .any(|n| n.ends_with("(its claim had lapsed: taken back to open this review)")),
        "{:?}",
        notes(&p, "T-1")
    );
}

#[test]
fn a_task_another_agent_holds_is_taken_over_by_the_review() {
    let claims = json!({"T-1": claim("T-1", "claude:2", LATER)});
    let theirs = json!({"id": "T-1", "name": "T-1", "type": "feature", "status": "in_progress", "started_by": "claude:2"});
    let mut p = project_at(
        &tasks(&[theirs]),
        &claims,
        AGENT,
        MemoryRuntime::default().at_iso(NOW),
    );
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    assert!(has_review(&p, "CR-1"));
    let t1 = task(&p, "T-1");
    assert_eq!(t1["status"], "in_review");
    assert!(
        t1["notes"].to_string().contains("Taken over from claude:2"),
        "{t1}"
    );
}

#[test]
fn a_round_after_changes_were_asked_puts_the_task_back_in_review() {
    let p = opened();
    let mut hakan = as_actor(p, HAKAN);
    submit(
        &mut hakan,
        &cr1(),
        Verdict::RequestChanges,
        Some("Fix it."),
        None,
    )
    .unwrap();
    assert_eq!(task(&hakan, "T-1")["review_state"], "changes_requested");
    let mut agent = as_actor(hakan, AGENT);
    let added = add_round(&mut agent, &cr1(), &round(AGENT)).unwrap();
    assert_eq!(
        (added.number, added.recorded),
        (2, None),
        "no version control: the round as it was made"
    );
    let t = task(&agent, "T-1");
    assert_eq!(
        (t["status"].as_str(), t["review_state"].as_str()),
        (Some("in_review"), Some("waiting"))
    );
    assert!(notes(&agent, "T-1").contains(&"CR-1: round 2".to_string()));
    assert_eq!(review(&agent, "CR-1").header.status, Status::Waiting);
}

#[test]
fn a_drafts_round_leaves_its_tasks_and_only_its_author_adds_one() {
    let mut p = project(&tasks(&[in_progress("T-1")]), AGENT);
    create(
        &mut p,
        new_review(&["T-1"], Status::Draft, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    assert_eq!(add_round(&mut p, &cr1(), &round(AGENT)).unwrap().number, 2);
    assert_eq!(task(&p, "T-1")["status"], "in_progress");
    let mut other = as_actor(p, "claude:2");
    assert!(add_round(&mut other, &cr1(), &round("claude:2")).is_err());
    assert_eq!(review(&other, "CR-1").rounds.len(), 2);
}

#[test]
fn a_round_takes_the_authors_lapsed_task_back_before_it_goes_in_review() {
    let runtime = MemoryRuntime::default().at_iso(NOW);
    let clock = Arc::clone(runtime.clock());
    let mut p = project_at(&tasks(&[in_progress("T-1")]), &json!({}), AGENT, runtime);
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    let mut hakan = as_actor(p, HAKAN);
    submit(
        &mut hakan,
        &cr1(),
        Verdict::RequestChanges,
        Some("Fix it."),
        None,
    )
    .unwrap();
    let mut agent = as_actor(hakan, AGENT);
    crate::changes::change_task_status(&mut agent, &plain(Command::Start), &tid("T-1"), None)
        .unwrap();
    clock.advance(Duration::from_hours(3));
    crate::claims::expire_claims(&mut agent).unwrap();
    assert_eq!(task(&agent, "T-1")["status"], "todo");
    add_round(&mut agent, &cr1(), &round(AGENT)).unwrap();
    assert_eq!(task(&agent, "T-1")["status"], "in_review");
    assert!(
        notes(&agent, "T-1")
            .contains(&"CR-1: round 2 (its claim had lapsed: taken back for this round)".into())
    );
}

/// ATM-725: in git, a round of a range is recorded from where the last one ended, and says so when its range started
/// elsewhere
#[test]
fn a_round_in_git_is_recorded_as_its_increment() {
    use atm_vcs::fake::{FakeRepository, id};
    let mut repo = FakeRepository::default();
    for name in ["a", "b", "c"] {
        repo.commit_on_head(name, name, &[("x.rs", Some(name.as_bytes()))]);
    }
    let mut p =
        super::super::test_support::project_on(&tasks(&[in_progress("T-1")]), AGENT, repo.handle());
    // A commit round, as a range makes it (ADR-018 §2), the range's base given apart
    let at = |head: &str| crate::reviews::RoundKind::Commit {
        commit: id(head).to_string(),
        version: atm_review::rounds::COMMIT_ROUND_FORMAT,
    };
    let commit_round = |head: &str| crate::reviews::Increment {
        version: at_commit(&id(head)),
        ..round(AGENT)
    };
    let a = id("a");
    let mut first = new_review(&["T-1"], Status::Draft, Some(AGENT));
    first = crate::reviews::new_code_review(first.data, first.covers, at_commit(&a));
    create(&mut p, first, &commit_round("b")).unwrap();
    let next = crate::reviews::Increment {
        note: atm_review::code_review::Markdown::new("Fixed c1."),
        ..commit_round("c")
    };
    let range = atm_review::rounds::RangeRound {
        round: next,
        base: a,
    };
    let added = super::add_range_round(&mut p, &cr1(), &range).unwrap();
    let recorded = added.recorded.unwrap();
    let (a, b) = (id("a").to_string(), id("b").to_string());
    assert!(
        recorded.starts_with(&format!(
            "its range started at {}, not where round 1 ended ({})",
            &a[..12],
            &b[..12]
        )),
        "{recorded}"
    );
    // Recorded from round 1's commit, the round keeps its author's note (ATM-1115)
    let second = &review(&p, "CR-1").rounds[1];
    assert_eq!(
        (&second.kind, second.note.as_deref()),
        (&at("c"), Some("Fixed c1."))
    );
    assert_eq!(
        review(&p, "CR-1").header.baseline.map(|b| b.to_string()),
        Some(id("a").to_string()),
        "the review's baseline, as it opened"
    );
}

/// ADR-018 §7: each commit round's commit is kept as the review opens and as a round is added, last; a keep refused
/// says the round is recorded and what isn't kept, the review and its tasks left as the command made them
#[test]
fn a_commit_rounds_commit_is_kept_and_a_refused_keep_says_so_with_the_round_recorded() {
    use atm_vcs::fake::{FakeRepository, id};
    let mut repo = FakeRepository::default();
    for name in ["a", "b", "c"] {
        repo.commit_on_head(name, name, &[("x.rs", Some(name.as_bytes()))]);
    }
    // Round 2's keep already holds another commit (a review folder copied from another clone)
    let second = atm_vcs::KeepName::new(&["rounds", "CR-1", "2"]).unwrap();
    repo.keeps.insert(second.clone(), id("a"));
    let vcs = repo.handle();
    let mut p =
        super::super::test_support::project_on(&tasks(&[in_progress("T-1")]), AGENT, vcs.clone());
    let commit_round = |head: &str| crate::reviews::Increment {
        version: at_commit(&id(head)),
        ..round(AGENT)
    };
    let first = new_review(&["T-1"], Status::Waiting, Some(AGENT));
    let first = crate::reviews::new_code_review(first.data, first.covers, at_commit(&id("a")));
    create(&mut p, first, &commit_round("b")).unwrap();
    let first_keep = atm_vcs::KeepName::new(&["rounds", "CR-1", "1"]).unwrap();
    assert_eq!(vcs.kept(&first_keep), Some(id("b")));
    let refused = add_round(&mut p, &cr1(), &commit_round("c"))
        .unwrap_err()
        .to_string();
    assert!(
        refused.starts_with("CR-1 round 2 is recorded, but its commit isn't kept"),
        "{refused}"
    );
    assert_eq!(review(&p, "CR-1").rounds.len(), 2);
    assert_eq!(task(&p, "T-1")["status"], "in_review");
    assert_eq!(vcs.kept(&second), Some(id("a")));
}

/// A task added whose claim lapsed while its agent worked is taken back first, then goes in review
#[test]
fn naming_the_authors_lapsed_task_takes_it_back_first() {
    let runtime = MemoryRuntime::default().at_iso(NOW);
    let clock = Arc::clone(runtime.clock());
    let mut p = project_at(
        &tasks(&[in_progress("T-1"), with_status("T-2", "todo")]),
        &json!({}),
        AGENT,
        runtime,
    );
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    crate::changes::change_task_status(&mut p, &plain(Command::Start), &tid("T-2"), None).unwrap();
    clock.advance(Duration::from_hours(3));
    crate::claims::expire_claims(&mut p).unwrap();
    assert_eq!(task(&p, "T-2")["status"], "todo");
    set_tasks(
        &mut p,
        &cr1(),
        &[atm_common::TaskHandle::parse("T-2").unwrap()],
        &[],
    )
    .unwrap();
    assert_eq!(task(&p, "T-2")["status"], "in_review");
}

/// A decision's check reads the tasks a change's rules reach beyond the list: a dependency looked for in the archive
#[test]
fn a_decisions_check_looks_for_a_dependency_in_the_archive() {
    let mut t1 = in_progress("T-1");
    t1["dependencies"] = json!(["T-0"]);
    let mut p = project(&tasks(&[t1]), AGENT);
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    let mut hakan = as_actor(p, HAKAN);
    submit(
        &mut hakan,
        &cr1(),
        Verdict::RequestChanges,
        Some("Fix."),
        None,
    )
    .unwrap();
    let back = plain(Command::Start);
    let checked = check_decision(&hakan, &super::super::test_support::tids(&["T-1"]), &back);
    assert!(
        checked.is_err(),
        "its dependencies aren't done: {checked:?}"
    );
}

#[test]
fn the_author_edits_the_summary_and_no_one_else() {
    let p = opened();
    let mut agent = p;
    edit_summary(&mut agent, &cr1(), "What it does").unwrap();
    assert_eq!(review(&agent, "CR-1").summary, "What it does");
    let mut hakan = as_actor(agent, HAKAN);
    assert!(edit_summary(&mut hakan, &cr1(), "Mine").is_err());
    assert_eq!(review(&hakan, "CR-1").summary, "What it does");
}

#[test]
fn a_reviewers_decision_is_each_task_s_and_a_comment_moves_none() {
    for (verdict, state, status) in [
        (Verdict::Approve, "approved", Status::Approved),
        (
            Verdict::RequestChanges,
            "changes_requested",
            Status::ChangesRequested,
        ),
        (Verdict::Comment, "waiting", Status::Waiting),
    ] {
        let mut hakan = as_actor(opened(), HAKAN);
        submit(&mut hakan, &cr1(), verdict, Some("Said."), None).unwrap();
        assert_eq!(review(&hakan, "CR-1").header.status, status, "{verdict:?}");
        let t = task(&hakan, "T-1");
        assert_eq!(
            (t["status"].as_str(), t["review_state"].as_str()),
            (Some("in_review"), Some(state)),
            "{verdict:?}"
        );
    }
}

#[test]
fn the_author_never_decides_its_own_review() {
    let mut agent = opened();
    let refused = submit(&mut agent, &cr1(), Verdict::Approve, None, None).unwrap_err();
    assert!(
        refused.to_string().contains("is decided by its reviewers"),
        "{refused}"
    );
    assert_eq!(review(&agent, "CR-1").header.status, Status::Waiting);
    assert_eq!(task(&agent, "T-1")["review_state"], "waiting");
}

#[test]
fn closing_moves_no_task_unless_it_rejects_them() {
    let mut hakan = as_actor(opened(), HAKAN);
    close(&mut hakan, &cr1(), "not needed", false).unwrap();
    assert_eq!(review(&hakan, "CR-1").header.status, Status::Closed);
    assert_eq!(task(&hakan, "T-1")["review_state"], "waiting");
    let mut hakan = as_actor(opened(), HAKAN);
    close(&mut hakan, &cr1(), "wrong approach", true).unwrap();
    let t = task(&hakan, "T-1");
    assert_eq!(t["review_state"], "rejected");
    assert!(
        t["notes"]
            .to_string()
            .contains("CR-1 closed: wrong approach"),
        "{}",
        t["notes"]
    );
}

#[test]
fn tasks_are_named_or_unnamed_linked_unlinked_and_noted() {
    let mut agent = opened();
    let header = set_tasks(
        &mut agent,
        &cr1(),
        &[atm_common::TaskHandle::parse("T-2").unwrap()],
        &[atm_common::TaskHandle::parse("T-1").unwrap()],
    )
    .unwrap();
    assert_eq!(
        header.tasks,
        ["T-2"].map(|t| atm_common::TaskHandle::parse(t).unwrap())
    );
    let t2 = task(&agent, "T-2");
    assert_eq!(
        (t2["status"].as_str(), &t2["code_reviews"][0]["ref"]),
        (Some("in_review"), &json!("CR-1"))
    );
    assert_eq!(task(&agent, "T-1").get("code_reviews"), None);
    assert!(notes(&agent, "T-1").contains(&"No longer reviewed in CR-1".to_string()));
}

#[test]
fn a_task_added_that_cant_follow_the_review_refuses_the_change_and_writes_nothing() {
    let mut p = project(
        &tasks(&[in_progress("T-1"), with_status("T-3", "blocked")]),
        AGENT,
    );
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    let refused = set_tasks(
        &mut p,
        &cr1(),
        &[atm_common::TaskHandle::parse("T-3").unwrap()],
        &[],
    )
    .unwrap_err();
    assert!(refused.to_string().contains("it is blocked"), "{refused}");
    assert_eq!(
        review(&p, "CR-1").header.tasks,
        ["T-1"].map(|t| atm_common::TaskHandle::parse(t).unwrap())
    );
    assert_eq!(task(&p, "T-3").get("code_reviews"), None);
}

#[test]
fn a_review_of_nobodys_change_yet_becomes_the_agents_whose_task_it_names() {
    let mut hakan = project(&tasks(&[in_progress("T-1")]), HAKAN);
    create(
        &mut hakan,
        new_review(&[], Status::Draft, None),
        &round(HAKAN),
    )
    .unwrap();
    let header = set_tasks(
        &mut hakan,
        &cr1(),
        &[atm_common::TaskHandle::parse("T-1").unwrap()],
        &[],
    )
    .unwrap();
    assert_eq!(header.author.unwrap(), AGENT);
}

#[test]
fn a_decision_is_checked_on_each_task_in_review_before_any_is_written() {
    let p = opened();
    let ids = super::super::test_support::tids;
    // A task not in review is left out, as the decision leaves it
    let approve = plain(Command::Approve);
    check_decision(&p, &ids(&["T-1", "T-2"]), &approve).unwrap();
    assert_eq!(
        check_decision(&p, &ids(&["T-9"]), &approve)
            .unwrap_err()
            .to_string(),
        "no task T-9"
    );
    let refused = check_decision(&p, &ids(&["T-1"]), &plain(Command::Unblock)).unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with("the decision can't reach T-1, so it isn't recorded: "),
        "{refused}"
    );
}

/// ATM-957: a task in review back to work (changes asked for) waits on another project's task, which is looked up
/// among the listed projects: one that isn't listed anywhere leaves it waiting
#[test]
fn a_decision_reads_another_projects_dependency() {
    let mut task = with_status("T-1", "in_review");
    task["dependencies"] = json!(["b-id:0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a01"]);
    task["review_state"] = json!("changes_requested");
    let ids = super::super::test_support::tids;
    let unlisted = project(&tasks(&[task.clone()]), AGENT);
    let refused = check_decision(&unlisted, &ids(&["T-1"]), &plain(Command::Start)).unwrap_err();
    assert!(
        refused
            .to_string()
            .ends_with("waiting on b-id:0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a01 (missing)"),
        "{refused}"
    );
    // Listed, and done there: it may go back to work
    let done = json!({"id": "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a01", "number": 1, "key_final": true,
        "name": "the API", "status": "done"});
    let meta = json!({"id": "b-id", "format": 2, "key": "ATM", "next_number": 2});
    let b = atm_db::MemoryStore::new(
        vec![serde_json::from_value(done).unwrap()],
        Vec::new(),
        meta.as_object().unwrap(),
    )
    .unwrap();
    let runtime = MemoryRuntime::default()
        .at_iso(NOW)
        .listing("default", "atm", b);
    let listed = project_at(&tasks(&[task]), &json!({}), AGENT, runtime);
    check_decision(&listed, &ids(&["T-1"]), &plain(Command::Start)).unwrap();
}
