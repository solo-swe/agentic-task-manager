use atm_common::rules::ForeignDependency;
use atm_common::{
    Actor, Claim, Error, ForeignReference, Instant, Person, Result, Task, TaskId, Vocabulary,
};
use atm_db::working::ChangeData;

use super::records::record_start;
use super::scope::TaskScope;
use super::worktrees::apply_resolutions;
use super::{archived_tasks, last_archived, record_person};
use crate::leases::expire;
use crate::loop_rules::{Selection, next_task};
use crate::project::Project;
use crate::state::{Command, StatusCommand, change_status};

/// What `atm loop next` found: the task (after its start, with `--claim`), its new claim, why there is none, and the
/// claims that expired on the way.
#[derive(Debug, Clone, Default)]
pub struct NextTask {
    /// The next task, if there is one.
    pub task: Option<Task>,
    /// Its claim, when it was claimed.
    pub claim: Option<Claim>,
    /// Why there is none.
    pub reason: Option<String>,
    /// The claims whose lease ran out on the way.
    pub expired: Vec<Claim>,
}

/// `atm loop next`: the task the loop takes next for the project's actor (the dashboard's Next up is the same rule);
/// with `claim`, started (in `status`, one of the active kind, when given) and claimed in the same change, so no
/// other agent can take it.
///
/// # Errors
/// A selection that can't be (an unknown sprint), a start the state machine refuses, a store error.
pub fn next_task_for(
    project: &mut Project,
    sel: &Selection,
    with_user: bool,
    claim: bool,
    status: Option<&str>,
) -> Result<NextTask> {
    let actor = project.actor().cloned();
    let now = project.now();
    let person = claim
        .then(|| project.vcs().and_then(|vcs| vcs.user()))
        .flatten();
    let runtime = project.shared_runtime();
    let foreign = |other: &ForeignReference| crate::foreign::status(&*runtime, other);
    let next = super::retried(|| {
        let scope = TaskScope::every_task(project)?;
        project.write_changes(|coordination| {
            let mut work = scope.change_data(std::mem::take(coordination));
            let chosen = choose(
                &mut work,
                sel,
                with_user,
                claim,
                status,
                &Asker {
                    actor: actor.as_ref(),
                    person: person.as_ref(),
                    now,
                },
                &foreign,
            );
            *coordination = std::mem::take(&mut work.coordination);
            let (next, touched) = chosen?;
            Ok((scope.changes(&work.record, &touched), next))
        })
    })?;
    if let Some(task) = next.claim.as_ref().and_then(Claim::task) {
        crate::reviews::take_reviews(project, task)?;
    }
    Ok(next)
}

struct Asker<'a> {
    actor: Option<&'a Actor>,
    person: Option<&'a Person>,
    now: Instant,
}

fn choose(
    work: &mut ChangeData,
    sel: &Selection,
    with_user: bool,
    claim: bool,
    status: Option<&str>,
    asker: &Asker,
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
) -> Result<(NextTask, Vec<TaskId>)> {
    let Asker { actor, person, now } = *asker;
    let agent = actor;
    let vocab = Vocabulary::of_record(&work.record)?;
    let archive = archived_tasks(work)?;
    let in_archive = |id: &TaskId| Ok(last_archived(&archive, id));
    let expired = expire(work, &vocab, now);
    let mut touched: Vec<TaskId> = expired.iter().filter_map(|c| c.task().cloned()).collect();
    touched.extend(apply_resolutions(work, &vocab, &in_archive, foreign, now));
    let tasks = work.record.tasks().to_vec();
    let refs: Vec<&Task> = tasks.iter().collect();
    let here = work.here().clone();
    let (found, reason) = next_task(
        &vocab,
        work.record.info(),
        &refs,
        &work.coordination,
        here.worktree.as_ref(),
        sel,
        agent,
        with_user,
        &in_archive,
        foreign,
        now,
    )?;
    let mut task = found.cloned();
    let mut new = None;
    if claim && let Some(t) = task.as_mut() {
        let task_id = t
            .id()
            .cloned()
            .ok_or_else(|| Error::failed("the next task has no ID to claim it by"))?;
        change_status(
            t,
            &StatusCommand::Start,
            status,
            &vocab,
            &refs,
            actor,
            now,
            &in_archive,
            foreign,
        )?;
        record_person(t, Command::Start, person);
        if let Some(at) = work
            .record
            .tasks()
            .iter()
            .position(|v| v.id() == Some(&task_id))
        {
            work.tasks()[at] = t.clone();
        }
        let record = work.record.clone();
        new = Some(record_start(
            &mut work.coordination,
            &here,
            &record,
            &task_id,
            agent,
            now,
        ));
        touched.push(task_id);
    }
    Ok((
        NextTask {
            task: task.map(|t| atm_common::keys::with_key(work.record.info(), &t)),
            claim: new,
            reason,
            expired,
        },
        touched,
    ))
}

#[cfg(test)]
mod tests;
