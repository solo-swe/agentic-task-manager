//! What the agent hasn't read (ATM-708): the inbox, and the line every command says while there is some.

use std::time::Duration;

use atm_common::Instant;
use atm_common::review_watch::{WatchCursor, WatchReader};
use atm_db::{WatchKey, WatchStore};

use super::{
    Actor, HashMap, HashSet, Path, Project, Result, ReviewEvent, ReviewStore, Status, look,
    reviews, save_cursor, starting_point, watch_key, watches,
};

// What the agent has read (ATM-708) is the inbox's cursor (`WatchReader::Inbox`), beside the watch's: moved by
// [`inbox`] and by a watch with `--once` (which ends to be read), never by a watch that runs on, whose lines go to a
// file the agent may not read. What is past the watch's cursor but not this one was told and not read.

/// How far before a cursor was written its look reads the reviews changed: the time it was written and a review's own
/// (to the second) may disagree a little; what was seen already isn't told again.
pub(super) const CHANGED_SLACK: Duration = Duration::from_secs(5);

/// When `cursor` was written, as its store says, less [`CHANGED_SLACK`].
pub(super) fn written_at(cursor: &WatchCursor) -> Option<Instant> {
    cursor.written.map(|written| written - CHANGED_SLACK)
}

/// A cursor, and the time the reviews changed after it are to be read from.
type Start = (HashSet<String>, HashMap<String, Status>, Option<Instant>);

/// Where the inbox starts: its own cursor; the first time, the watch's (what was told before the inbox existed counts
/// as read, once), else from `now`. With the time it was written: only the reviews changed since can hold what is
/// unread.
pub(super) fn inbox_start(
    store: &dyn ReviewStore,
    watches: &dyn WatchStore,
    key: &WatchKey,
    now: Instant,
) -> Result<Start> {
    if let Some(cursor) = watches.cursor(key, WatchReader::Inbox) {
        let since = written_at(&cursor);
        return Ok((cursor.seen.into_iter().collect(), cursor.statuses, since));
    }
    // Kept at once: what a watch tells after this is unread until the inbox is read
    let (mut seen, mut statuses, since) = if let Some(watched) =
        watches.cursor(key, WatchReader::Watch)
    {
        let since = written_at(&watched);
        (watched.seen.into_iter().collect(), watched.statuses, since)
    } else {
        let (seen, statuses) = starting_point(store, watches, key, WatchReader::Inbox, None, now)?;
        (seen, statuses, Some(now - CHANGED_SLACK))
    };
    save_cursor(
        watches,
        key,
        WatchReader::Inbox,
        &mut seen,
        &mut statuses,
        now,
    );
    Ok((seen, statuses, since))
}

/// What `me` hasn't read about its work (ATM-708): every person's comment and decision since it last read its inbox,
/// as a watch prints them, oldest first; with `read`, they are read from now on (`atm review inbox`, the hook);
/// without, only looked at (the line every command prints).
///
/// # Errors
/// The reviews can't be read.
pub fn inbox(project: &Project, me: &Actor, read: bool) -> Result<Vec<ReviewEvent>> {
    let root = project.root().map(Path::to_path_buf);
    let key = watch_key(project, me);
    let store = reviews::store(project)?;
    let now = project.now();
    let (mut seen, mut statuses, since) = inbox_start(&*store, watches(project), &key, now)?;
    // Only the reviews changed since it was last read: cheap on every command while nothing changed
    let news = look(
        project,
        root.as_deref(),
        me,
        &*store,
        since,
        &mut seen,
        &mut statuses,
    )?;
    // Nothing unread: a look only moves past what is passed over for good, so it is kept too, and the next command
    // reads only what changes after this
    if read || news.is_empty() {
        save_cursor(
            watches(project),
            &key,
            WatchReader::Inbox,
            &mut seen,
            &mut statuses,
            now,
        );
    }
    Ok(news)
}

/// What every command an agent runs says on stderr while it has unread events about its work (ATM-708): how many, and
/// which, until it reads them. It doesn't depend on the agent remembering to read a watch's output. None for a person,
/// with nothing unread, or when the reviews can't be read (never in the command's way).
#[must_use]
pub fn unread_line(project: &Project, me: &Actor) -> Option<String> {
    if !me.is_agent() {
        return None;
    }
    unread_summary(&inbox(project, me, false).ok()?)
}

/// The unread line for `unread` events: the first three, and how many more; none without any.
pub(super) fn unread_summary(unread: &[ReviewEvent]) -> Option<String> {
    if unread.is_empty() {
        return None;
    }
    let n = unread.len();
    let mut listed: Vec<String> = unread.iter().take(3).map(ReviewEvent::headline).collect();
    if n > 3 {
        listed.push(format!("{} more", n - 3));
    }
    Some(format!(
        "{n} unread about your work: {}. `atm review inbox` shows them (and marks them read)",
        listed.join(", ")
    ))
}
