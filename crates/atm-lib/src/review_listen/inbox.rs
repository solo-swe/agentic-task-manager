use std::time::Duration;

use atm_common::Instant;
use atm_common::review_watch::{WatchCursor, WatchReader};
use atm_db::{WatchKey, WatchStore};

use super::{
    Actor, HashMap, HashSet, Path, Project, Result, ReviewEvent, ReviewStore, Status, look,
    reviews, save_cursor, starting_point, watch_key, watches,
};

pub(super) const CHANGED_SLACK: Duration = Duration::from_secs(5);

pub(super) fn written_at(cursor: &WatchCursor) -> Option<Instant> {
    cursor.written.map(|written| written - CHANGED_SLACK)
}

type Start = (HashSet<String>, HashMap<String, Status>, Option<Instant>);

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

/// What `me` hasn't read about its work (ATM-708): the comments and decisions a watch would print since it last read
/// its inbox (a person's, or another agent's on a review `me` answers), oldest first; with `read`, they are read from
/// now on (`atm review inbox`, the hook); without, only looked at (the line every command prints).
///
/// # Errors
/// The reviews can't be read.
pub fn inbox(project: &Project, me: &Actor, read: bool) -> Result<Vec<ReviewEvent>> {
    let root = project.root().map(Path::to_path_buf);
    let key = watch_key(project, me);
    let store = reviews::store(project)?;
    let now = project.now();
    let (mut seen, mut statuses, since) = inbox_start(&*store, watches(project), &key, now)?;
    let news = look(
        project,
        root.as_deref(),
        me,
        &*store,
        since,
        &mut seen,
        &mut statuses,
    )?;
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
