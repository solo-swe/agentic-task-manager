//! What the agent hasn't read (ATM-708): the inbox, and the line every command says while there is some.

use std::time::Duration;

use atm_common::Instant;

use super::{
    Actor, HashMap, HashSet, Path, PathBuf, Project, Result, ReviewEvent, ReviewStore, Status,
    cursor_of, look, read_cursor, reviews, save_cursor, starting_point,
};

/// What the agent has read (ATM-708): beside the watch's `cursor`, the same kind of cursor, moved by [`inbox`] and by
/// a watch with `--once` (which ends to be read), never by a watch that runs on, whose lines go to a file the agent
/// may not read. What is past the watch's cursor but not this one was told and not read.
pub(super) fn inbox_file(cursor: &Path) -> PathBuf {
    cursor.with_extension("inbox")
}

/// How far before a cursor was written its look reads the reviews changed: the time it was written and a review's own
/// (to the second) may disagree a little; what was seen already isn't told again.
pub(super) const CHANGED_SLACK: Duration = Duration::from_secs(5);

/// When the cursor in `file` was written, on the runtime's clock as it says (an older atm's, the file's time), less
/// [`CHANGED_SLACK`].
pub(super) fn written_at(file: &Path) -> Option<Instant> {
    let written = match read_cursor(file).and_then(|c| c.written) {
        Some(written) => written,
        None => Instant::from(std::fs::metadata(file).and_then(|m| m.modified()).ok()?),
    };
    Some(written - CHANGED_SLACK)
}

/// A cursor, and the time the reviews changed after it are to be read from.
type Start = (HashSet<String>, HashMap<String, Status>, Option<Instant>);

/// Where the inbox starts: its own cursor; the first time, the watch's (what was told before the inbox existed counts
/// as read, once), else from `now`. With the time it was written: only the reviews changed since can hold what is
/// unread.
pub(super) fn inbox_start(store: &dyn ReviewStore, cursor: &Path, now: Instant) -> Result<Start> {
    let file = inbox_file(cursor);
    if let Some(cursor) = read_cursor(&file) {
        return Ok((
            cursor.seen.into_iter().collect(),
            cursor.statuses,
            written_at(&file),
        ));
    }
    // Kept at once: what a watch tells after this is unread until the inbox is read
    let (mut seen, mut statuses, since) = if let Some(watched) = read_cursor(cursor) {
        (
            watched.seen.into_iter().collect(),
            watched.statuses,
            written_at(cursor),
        )
    } else {
        let (seen, statuses) = starting_point(store, &file, None, now)?;
        (seen, statuses, written_at(&file))
    };
    save_cursor(&file, &mut seen, &mut statuses, now);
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
    let cursor = cursor_of(project, me);
    let store = reviews::store(project)?;
    let now = project.now();
    let (mut seen, mut statuses, since) = inbox_start(&*store, &cursor, now)?;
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
        save_cursor(&inbox_file(&cursor), &mut seen, &mut statuses, now);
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
