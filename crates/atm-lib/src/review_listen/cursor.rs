//! Where an agent's watch was (ATM-624): what it told or passed over, and each review's status as it last saw it,
//! kept by the runtime's [`WatchStore`] per project and agent. The next watch starts from there, so what came while
//! none was watching is told, once: a harness may end a watch at any time (Claude Code's after 5 minutes).

use atm_common::review_watch::{WatchCursor, WatchReader};
use atm_db::{WatchKey, WatchStore};

use super::{
    Actor, Comment, HashMap, HashSet, Path, Project, Result, Review, ReviewHeader, ReviewStore,
    Status, Takeover, sha256_hex,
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

/// A take as the cursor knows it (ATM-1156): its review, its taker and its time. Under the review's own prefix, so it
/// carries over with the review's comments.
pub(super) fn take_key(review: &ReviewHeader, take: &Takeover) -> String {
    format!("{}/taken/{}/{}", review.id.0, take.by, take.at)
}

/// Carry `from`'s read position on `header`'s review over to `to` (ATM-1156: `to` takes the review over): `to`'s
/// watch and inbox start that review where `from`'s were, so their next look tells what came since `from` last read
/// it. `to`'s other reviews stay where they were; a cursor it had none of starts from now first, as a first watch
/// does. Nothing to carry when `from` never watched.
///
/// # Errors
/// The reviews can't be read.
pub(crate) fn carry_cursor(
    project: &Project,
    header: &ReviewHeader,
    from: &Actor,
    to: &Actor,
) -> Result<()> {
    let store = crate::reviews::store(project)?;
    let watches = watches(project);
    let (theirs_key, mine_key) = (watch_key(project, from), watch_key(project, to));
    let now = project.now();
    let prefix = format!("{}/", header.id.0);
    for reader in [WatchReader::Watch, WatchReader::Inbox] {
        let Some(theirs) = watches.cursor(&theirs_key, reader) else {
            continue;
        };
        if watches.cursor(&mine_key, reader).is_none() {
            starting_point(&*store, watches, &mine_key, reader, None, now)?;
        }
        watches.keep_cursor(&mine_key, reader, &mut |mine| {
            let mut mine = mine.unwrap_or_default();
            mine.seen.retain(|key| !key.starts_with(&prefix));
            mine.seen.extend(
                theirs
                    .seen
                    .iter()
                    .filter(|key| key.starts_with(&prefix))
                    .cloned(),
            );
            mine.seen.sort();
            mine.seen.dedup();
            match theirs.statuses.get(&header.id.0) {
                Some(status) => mine.statuses.insert(header.id.0.clone(), *status),
                None => mine.statuses.remove(&header.id.0),
            };
            mine
        });
    }
    Ok(())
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
/// reviews ten thousand times a look), as served: a watch tells comments and statuses, never a round's files.
pub(super) fn all_reviews(store: &dyn ReviewStore) -> Result<Vec<Review>> {
    Ok(store
        .reviews()?
        .iter()
        .map(atm_review::wire::review)
        .collect())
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
        // A take from before then is passed over (ATM-1156); one since is told to whom it was taken from
        if let Some(take) = review
            .header
            .worker
            .as_ref()
            .filter(|t| since.is_none_or(|s| t.at < s))
        {
            seen.insert(take_key(&review.header, take));
        }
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
