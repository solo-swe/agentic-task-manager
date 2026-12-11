//! Whether a watch runs (ATM-642): its lease, the agent's watch state, and the reminder when none runs.

use std::time::Duration;

use atm_common::review::ReviewRef;
use atm_common::{Instant, TaskHandle};

use super::{
    Actor, HashSet, Path, PathBuf, Project, Result, ReviewFilter, ReviewHeader, ReviewStore,
    cursor_of, keyed_now, reviews,
};

/// How long a watch's lease lasts unrenewed (ATM-642). A watch renews it on every look, at least every [`RECHECK`], so
/// one that stopped, crashed or was killed is known to within this.
pub(super) const LEASE: Duration = Duration::from_secs(60);

/// How long atm stays quiet after reminding an agent that it isn't watching, unless something new came meanwhile.
pub(super) const REMIND_EVERY: Duration = Duration::from_secs(600);

/// The lease of this process's watch beside its `cursor`: one per watch (ATM-663, R12: watches sharing one, the first
/// to end removed it while the others ran).
pub(super) fn lease_file(cursor: &Path) -> PathBuf {
    cursor.with_extension(format!("{}.live", std::process::id()))
}

/// Whether any watch with this `cursor` (the agent's on the project) holds its lease at `now` (an older atm's one
/// shared lease, `<cursor>.live`, too). Leases that ran out are removed on the way: their watches were killed.
pub(super) fn any_lease_holds(cursor: &Path, now: Instant) -> bool {
    let (Some(dir), Some(stem)) = (cursor.parent(), cursor.file_stem().and_then(|s| s.to_str()))
    else {
        return false;
    };
    let prefix = format!("{stem}.");
    let mut holding = false;
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let lease = Path::new(&name).extension().is_some_and(|e| e == "live");
        if !(lease && name.starts_with(&prefix)) {
            continue;
        }
        if holds(std::fs::read_to_string(entry.path()).ok().as_deref(), now) {
            holding = true;
        } else {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    holding
}

/// When atm last reminded the agent that it wasn't watching: beside its `cursor`.
pub(super) fn reminded_file(cursor: &Path) -> PathBuf {
    cursor.with_extension("reminded")
}

/// A running watch's lease (ATM-642): until when it is known to run, in seconds since 1970, written while it runs
/// and removed when it ends. Each watch has its own ([`lease_file`]).
pub(super) struct Lease(PathBuf);

impl Lease {
    pub(super) fn take(file: PathBuf) -> Self {
        let lease = Self(file);
        lease.renew();
        lease
    }

    /// A lease that can't be written only means atm may remind the agent that it isn't watching.
    pub(super) fn renew(&self) {
        if let Some(dir) = self.0.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let until = Instant::real_now() + LEASE;
        let _ = atm_common::home::write_private_atomic(&self.0, &until.unix_seconds().to_string());
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Whether a lease reading `text` (its end, in seconds since 1970) still holds at `now`.
pub(super) fn holds(text: Option<&str>, now: Instant) -> bool {
    text.and_then(|t| t.trim().parse::<i64>().ok())
        .is_some_and(|until| Instant::from_unix_seconds(until) > now)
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
}

/// The open reviews of `me`'s work among `headers`, and those of them changed after `last_watch`.
pub(super) fn open_and_changed(
    headers: &[ReviewHeader],
    mine: &HashSet<TaskHandle>,
    me: &Actor,
    last_watch: Option<Instant>,
) -> (Vec<ReviewRef>, Vec<ReviewRef>) {
    let mut open: Vec<&ReviewHeader> = headers
        .iter()
        .filter(|h| h.status.in_play())
        .filter(|h| {
            h.author.as_ref().is_some_and(|a| *a == *me) || h.tasks.iter().any(|t| mine.contains(t))
        })
        .collect();
    open.sort_by_key(|h| h.number);
    let changed = open
        .iter()
        .filter(|h| last_watch.is_some_and(|at| h.updated > at))
        .map(|h| h.reference.clone())
        .collect();
    (open.iter().map(|h| h.reference.clone()).collect(), changed)
}

/// Whether `me`'s reviews are watched now, and if not, what is open and what changed since its last watch. Cheap
/// enough for every command: the reviews' headers and the task list, no diffs.
///
/// # Errors
/// The reviews or the tasks can't be read.
pub fn watch_state(project: &Project, me: &Actor) -> Result<WatchState> {
    let cursor = cursor_of(project, me);
    if any_lease_holds(&cursor, Instant::real_now()) {
        return Ok(WatchState {
            running: true,
            ..WatchState::default()
        });
    }
    let store = reviews::store(project)?;
    let mut headers = store.list_reviews(&ReviewFilter::default())?;
    for header in &mut headers {
        keyed_now(project, &store, header);
    }
    let mine: HashSet<TaskHandle> = project
        .store()
        .list_tasks()?
        .iter()
        .filter(|t| t.started_by() == Some(&*me) || t.completed_by() == Some(&*me))
        .filter_map(|t| reviews::handle_of(project, t))
        .collect();
    // The last watch stopped when it last wrote its cursor
    let last_watch = std::fs::metadata(&cursor)
        .and_then(|m| m.modified())
        .ok()
        .map(Instant::from);
    let (open, since_last_watch) = open_and_changed(&headers, &mine, me, last_watch);
    Ok(WatchState {
        running: false,
        open,
        since_last_watch,
    })
}

/// When atm last reminded the agent, and what had changed then. `at` is kept in seconds since 1970, as the file has
/// always had it.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Reminder {
    at: i64,
    pub(super) changed: Vec<ReviewRef>,
}

impl Reminder {
    pub(super) fn new(at: Instant, changed: Vec<ReviewRef>) -> Self {
        Self {
            at: at.unix_seconds(),
            changed,
        }
    }

    pub(super) fn at(&self) -> Instant {
        Instant::from_unix_seconds(self.at)
    }
}

/// The reminder for `state` at `now`, after the one `last`: none while a watch runs or nothing of the agent's is
/// open; else once every [`REMIND_EVERY`], and at once when a review changed that the last one didn't name.
pub(super) fn reminder_for(
    state: &WatchState,
    last: Option<&Reminder>,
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

/// What atm says on stderr when agent `me` runs a command with no watch of its reviews running and one of them open
/// (ATM-642), at most every ten minutes unless one changed; none otherwise. Never in the way of the command: a state
/// that can't be read says nothing.
#[must_use]
pub fn reminder(project: &Project, me: &Actor) -> Option<String> {
    if !me.is_agent() {
        return None;
    }
    let state = watch_state(project, me).ok()?;
    let file = reminded_file(&cursor_of(project, me));
    let last: Option<Reminder> = std::fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    let now = Instant::real_now();
    let line = reminder_for(&state, last.as_ref(), now)?;
    let reminded = Reminder::new(now, state.since_last_watch);
    if let (Some(dir), Ok(text)) = (file.parent(), serde_json::to_string(&reminded)) {
        let _ = std::fs::create_dir_all(dir);
        let _ = atm_common::home::write_private_atomic(&file, &text);
    }
    Some(line)
}
