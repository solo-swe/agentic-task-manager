//! Where an agent's watch was (ATM-624): what it told or passed over, and each review's status as it last saw it,
//! kept by the runtime's [`WatchStore`] per project and agent. The next watch starts from there, so what came while
//! none was watching is told, once: a harness may end a watch at any time (Claude Code's after 5 minutes).

use atm_common::review_watch::{WatchCursor, WatchReader};
use atm_db::{WatchKey, WatchStore};

use super::{
    Actor, Comment, HashMap, HashSet, Path, Project, Result, Review, ReviewHeader, ReviewStore,
    Status, sha256_hex,
};

/// Whose watch: `me`'s, on `project`.
pub(super) fn watch_key(project: &Project, me: &Actor) -> WatchKey {
    WatchKey {
        project: project.root().map(Path::to_path_buf),
        agent: me.clone(),
    }
}

/// What the agents' watches keep, in `project`'s runtime.
pub(super) fn watches(project: &Project) -> &dyn WatchStore {
    project.runtime().watch_store()
}

/// A comment as the cursor knows it (ATM-663, R6): its review, its author, its time and a hash of its text, never its
/// number, which a merge renumbers when two clones gave the same one (a comment renumbered isn't told again).
pub(super) fn seen_key(review: &ReviewHeader, comment: &Comment) -> String {
    let text = &sha256_hex(comment.body.as_bytes())[..16];
    format!("{}/{}/{}/{text}", review.id.0, comment.author, comment.at)
}

/// The key older watches wrote (`review/cN`): still read, so a cursor from before ATM-663 tells nothing again.
pub(super) fn old_seen_key(review: &ReviewHeader, comment: &Comment) -> String {
    format!("{}/{}", review.id.0, comment.id.0)
}

/// Keep where `reader` is, merged with what the agent's other watches of the project kept meanwhile (ATM-663, R12:
/// each wrote its own over the others'), in one step of the store; `seen` and `statuses` become the merged ones, so a
/// comment another watch told isn't told again. Written at `now`.
pub(super) fn save_cursor(
    watches: &dyn WatchStore,
    key: &WatchKey,
    reader: WatchReader,
    seen: &mut HashSet<String>,
    statuses: &mut HashMap<String, Status>,
    now: atm_common::Instant,
) {
    watches.keep_cursor(key, reader, &mut |theirs| {
        if let Some(theirs) = theirs {
            seen.extend(theirs.seen);
            for (review, status) in theirs.statuses {
                statuses.entry(review).or_insert(status);
            }
        }
        let mut listed: Vec<String> = seen.iter().cloned().collect();
        listed.sort();
        WatchCursor {
            seen: listed,
            statuses: statuses.clone(),
            written: Some(now),
        }
    });
}

/// Every review the store holds, whole, in one read (ATM-708: a read per review read them all each time, a hundred
/// reviews ten thousand times a look).
pub(super) fn all_reviews(store: &dyn ReviewStore) -> Result<Vec<Review>> {
    store.reviews()
}

/// Where `reader` starts: the comments to pass over, and each review's status as last seen (a decision is a change to
/// a decided one, ATM-600). From its last cursor (ATM-624); from `since`, what came after it is left to tell; else
/// from `now`, the cursor kept so the next watch starts here.
pub(super) fn starting_point(
    store: &dyn ReviewStore,
    watches: &dyn WatchStore,
    key: &WatchKey,
    reader: WatchReader,
    since: Option<atm_common::Instant>,
    now: atm_common::Instant,
) -> Result<(HashSet<String>, HashMap<String, Status>)> {
    if since.is_none()
        && let Some(cursor) = watches.cursor(key, reader)
    {
        return Ok((cursor.seen.into_iter().collect(), cursor.statuses));
    }
    let mut seen = HashSet::new();
    let mut statuses = HashMap::new();
    for review in all_reviews(store)? {
        seen.extend(
            review
                .comments()
                .filter(|c| since.is_none_or(|s| c.at < s))
                .map(|c| seen_key(&review.header, c)),
        );
        // Decided since then: left out, so it is told
        if since.is_none_or(|s| review.header.updated < s) {
            statuses.insert(review.header.id.0.clone(), review.header.status);
        }
    }
    if since.is_none() {
        save_cursor(watches, key, reader, &mut seen, &mut statuses, now);
    }
    Ok((seen, statuses))
}
