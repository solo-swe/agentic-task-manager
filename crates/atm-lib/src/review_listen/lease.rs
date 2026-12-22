//! Whether a watch runs (ATM-642): its lease, the agent's watch state, and the reminder when none runs.

use std::time::Duration;

use atm_common::review::ReviewRef;
use atm_common::review_watch::{WatchReader, WatchReminder};
use atm_common::{Instant, TaskHandle};
use atm_db::{WatchKey, WatchStore};

use super::{
    Actor, HashSet, Project, Result, ReviewFilter, ReviewModel, ReviewStore, keyed_now, reviews,
    watch_key, watches,
};

/// How long a watch's lease lasts unrenewed (ATM-642). A watch renews it on every look, at least every [`RECHECK`], so
/// one that stopped, crashed or was killed is known to within this.
pub(super) const LEASE: Duration = Duration::from_secs(60);

/// How long atm stays quiet after reminding an agent that it isn't watching, unless something new came meanwhile.
pub(super) const REMIND_EVERY: Duration = Duration::from_secs(600);

/// A running watch's lease (ATM-642): until when it is known to run, kept while it runs and dropped when it ends.
/// Each watch has its own, its process's (ATM-663, R12: watches sharing one, the first to end removed it while the
/// others ran).
pub(super) struct Lease<'a> {
    watches: &'a dyn WatchStore,
    key: WatchKey,
}

impl<'a> Lease<'a> {
    pub(super) fn take(watches: &'a dyn WatchStore, key: WatchKey) -> Self {
        let lease = Self { watches, key };
        lease.renew();
        lease
    }

    /// A lease that can't be kept only means atm may remind the agent that it isn't watching.
    pub(super) fn renew(&self) {
        self.watches
            .renew_lease(&self.key, std::process::id(), Instant::real_now() + LEASE);
    }
}

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        self.watches.release_lease(&self.key, std::process::id());
    }
}

/// Whether an agent's reviews are watched (ATM-642): what `atm loop next --json` says as `watch`, and what atm reminds
/// an agent of when they aren't.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct WatchState {
    /// A watch of the agent's runs now.
    pub running: bool,
    /// Without one: the reviews of its work not decided yet (its own, or naming a task it worked), what a watch would
    /// tell it about, by number.
    pub open: Vec<ReviewRef>,
    /// Of those, the ones changed since its last watch stopped: a comment or a decision it hasn't been told. None
    /// before its first watch (that one starts from then).
    pub since_last_watch: Vec<ReviewRef>,
    /// Others' open reviews no one listens to that the agent may take over (ATM-1157, `atm review adopt`): their
    /// tasks held by no other agent's claim. By number, whether or not its own watch runs.
    pub orphaned: Vec<ReviewRef>,
}

/// Whether `who` listens on `project` now: a watch of theirs holds its lease (ATM-642, ATM-1156). Known on this machine
/// only: another clone's watches aren't.
#[must_use]
pub fn listens(project: &Project, who: &Actor) -> bool {
    watches(project).any_lease_holds(&watch_key(project, who), Instant::real_now())
}

/// Whether `me` answers `review` (its tasks keyed as they are now; ATM-1155): its worker once its task was taken;
/// before that, its author or whoever worked one of its tasks (`mine`, ATM-600).
pub(super) fn answered_by(review: &ReviewModel, mine: &HashSet<TaskHandle>, me: &Actor) -> bool {
    let data = review.data();
    match &data.worker {
        Some(take) => take.by == *me,
        None => {
            data.author.as_ref() == Some(me) || review.covers().iter().any(|t| mine.contains(t))
        }
    }
}

/// The open reviews of `me`'s work among `listed`, and those of them changed after `last_watch`.
pub(super) fn open_and_changed(
    listed: &[ReviewModel],
    mine: &HashSet<TaskHandle>,
    me: &Actor,
    last_watch: Option<Instant>,
) -> (Vec<ReviewRef>, Vec<ReviewRef>) {
    let mut open: Vec<&ReviewModel> = listed
        .iter()
        .filter(|r| r.data().status.in_play())
        .filter(|r| answered_by(r, mine, me))
        .collect();
    open.sort_by_key(|r| r.identity().number);
    let reference = |r: &&ReviewModel| r.identity().reference.clone();
    let changed = open
        .iter()
        .filter(|r| last_watch.is_some_and(|at| r.data().updated > at))
        .map(reference)
        .collect();
    (open.iter().map(reference).collect(), changed)
}

/// Whether `me`'s reviews are watched now, and if not, what is open and what changed since its last watch. Cheap
/// enough for every command: the reviews' headers and the task list, no diffs.
///
/// # Errors
/// The reviews or the tasks can't be read.
pub fn watch_state(project: &Project, me: &Actor) -> Result<WatchState> {
    let key = watch_key(project, me);
    let orphaned = crate::reviews::orphaned(project, me)?
        .into_iter()
        .map(|review| review.identity().reference.clone())
        .collect();
    if watches(project).any_lease_holds(&key, Instant::real_now()) {
        return Ok(WatchState {
            running: true,
            orphaned,
            ..WatchState::default()
        });
    }
    let store = reviews::store(project)?;
    // As a watch judges them (ATM-642)
    let listed: Vec<ReviewModel> = store
        .list(&ReviewFilter::default())?
        .iter()
        .map(|review| keyed_now(project, &*store, review))
        .collect();
    let mine: HashSet<TaskHandle> = project
        .store()
        .list_tasks()?
        .iter()
        .filter(|t| t.started_by() == Some(&*me) || t.completed_by() == Some(&*me))
        .filter_map(|t| reviews::handle_of(project, t))
        .collect();
    // The last watch stopped when it last wrote its cursor
    let last_watch = watches(project)
        .cursor(&key, WatchReader::Watch)
        .and_then(|c| c.written);
    let (open, since_last_watch) = open_and_changed(&listed, &mine, me, last_watch);
    Ok(WatchState {
        running: false,
        open,
        since_last_watch,
        orphaned,
    })
}

/// The line naming `orphaned` reviews to an agent (ATM-1157, Q4: to any agent in the project, so a new session hears
/// of its predecessor's on its first command): those not `named` before, each once. The line and the reviews it names;
/// none when nothing new is orphaned.
pub(super) fn orphan_line_for(
    orphaned: &[ReviewRef],
    named: &[ReviewRef],
) -> Option<(String, Vec<ReviewRef>)> {
    let new: Vec<ReviewRef> = orphaned
        .iter()
        .filter(|r| !named.contains(r))
        .cloned()
        .collect();
    let line = match new.as_slice() {
        [] => return None,
        [one] => format!(
            "{one} has no one listening: `atm review adopt {one}` if its task is yours to take"
        ),
        many => format!(
            "{} have no one listening: `atm review adopt <review>` for one whose task is yours to take, or `atm \
             review adopt --orphaned` for all of them",
            many.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    };
    Some((line, new))
}

/// The reminder for `state` at `now`, after the one `last`: none while a watch runs or nothing of the agent's is
/// open; else once every [`REMIND_EVERY`], and at once when a review changed that the last one didn't name.
pub(super) fn reminder_for(
    state: &WatchState,
    last: Option<&WatchReminder>,
    now: Instant,
) -> Option<String> {
    if state.running || state.open.is_empty() {
        return None;
    }
    let new = state
        .since_last_watch
        .iter()
        .any(|r| last.is_none_or(|l| !l.changed.contains(r)));
    // A reminder written later than now (a clock set back) is as recent as one written now
    if !new
        && last.is_some_and(|l| {
            now.duration_since(l.at())
                .is_none_or(|ago| ago < REMIND_EVERY)
        })
    {
        return None;
    }
    let listed = |refs: &[ReviewRef]| {
        refs.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let n = state.open.len();
    let open = if n <= 3 {
        listed(&state.open)
    } else {
        format!("{}, … {}", listed(&state.open[..2]), state.open[n - 1])
    };
    let changed = if state.since_last_watch.is_empty() {
        String::new()
    } else {
        format!(
            "; changed since your last watch: {}",
            listed(&state.since_last_watch)
        )
    };
    Some(format!(
        "you aren't watching your reviews ({n} open: {open}{changed}). Start `atm review watch --json --once` as \
         a background command, read what it prints when it ends, and start it again (atm docs reviews)"
    ))
}

/// What atm says on stderr when agent `me` runs a command: with no watch of its reviews running and one of them open
/// (ATM-642), at most every ten minutes unless one changed; and others' open reviews no one listens to that it may
/// take, each once (ATM-1157). No line otherwise. Never in the way of the command: a state that can't be read says
/// nothing.
#[must_use]
pub fn reminder(project: &Project, me: &Actor) -> Vec<String> {
    if !me.is_agent() {
        return Vec::new();
    }
    let Ok(state) = watch_state(project, me) else {
        return Vec::new();
    };
    let key = watch_key(project, me);
    let last = watches(project).reminder(&key);
    let now = Instant::real_now();
    let mut lines = Vec::new();
    let mut kept = last.clone();
    if let Some(line) = reminder_for(&state, last.as_ref(), now) {
        lines.push(line);
        let mut next = WatchReminder::new(now, state.since_last_watch.clone());
        next.orphans_named = last
            .as_ref()
            .map(|l| l.orphans_named.clone())
            .unwrap_or_default();
        kept = Some(next);
    }
    let named = last.as_ref().map_or(&[][..], |l| &l.orphans_named[..]);
    if let Some((line, new)) = orphan_line_for(&state.orphaned, named) {
        lines.push(line);
        kept.get_or_insert_default().orphans_named.extend(new);
    }
    if let Some(kept) = kept.filter(|k| Some(k) != last.as_ref()) {
        watches(project).keep_reminder(&key, &kept);
    }
    lines
}
