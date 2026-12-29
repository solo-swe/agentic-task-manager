use atm_common::review_watch::{WatchCursor, WatchReader};
use atm_db::{WatchKey, WatchStore};

use super::{
    Actor, Chain, Comment, HashMap, HashSet, Path, Project, Result, ReviewIdentity, ReviewStore,
    Status, Takeover, sha256_hex,
};

pub(super) fn watch_key(project: &Project, me: &Actor) -> WatchKey {
    WatchKey {
        project: project.root().map(Path::to_path_buf),
        agent: me.clone(),
    }
}

pub(super) fn watches(project: &Project) -> &dyn WatchStore {
    project.runtime().watch_store()
}

pub(super) fn seen_key(review: &ReviewIdentity, comment: &Comment) -> String {
    let text = &sha256_hex(comment.content.body.as_str().as_bytes())[..16];
    format!(
        "{}/{}/{}/{text}",
        review.id.0, comment.content.author, comment.at
    )
}

pub(super) fn take_key(review: &ReviewIdentity, take: &Takeover) -> String {
    format!("{}/taken/{}/{}", review.id.0, take.by, take.at)
}

pub(crate) fn carry_cursor(
    project: &Project,
    review: &atm_common::review::ReviewId,
    from: &Actor,
    to: &Actor,
) -> Result<()> {
    let store = crate::reviews::store(project)?;
    let watches = watches(project);
    let (theirs_key, mine_key) = (watch_key(project, from), watch_key(project, to));
    let now = project.now();
    let prefix = format!("{}/", review.0);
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
            match theirs.statuses.get(&review.0) {
                Some(status) => mine.statuses.insert(review.0.clone(), *status),
                None => mine.statuses.remove(&review.0),
            };
            mine
        });
    }
    Ok(())
}

pub(super) fn old_seen_key(review: &ReviewIdentity, comment: &Comment) -> String {
    format!("{}/{}", review.id.0, comment.content.id.0)
}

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
    for review in store.list(&atm_review::ReviewFilter::default())? {
        let (identity, data) = (review.identity(), review.data());
        seen.extend(
            review
                .chains()
                .iter()
                .flat_map(Chain::published)
                .map(|(c, _)| c)
                .filter(|c| since.is_none_or(|s| c.at < s))
                .map(|c| seen_key(identity, c)),
        );
        if let Some(take) = data
            .worker
            .as_ref()
            .filter(|t| since.is_none_or(|s| t.at < s))
        {
            seen.insert(take_key(identity, take));
        }
        if since.is_none_or(|s| data.updated < s) {
            statuses.insert(identity.id.0.clone(), data.status);
        }
    }
    if since.is_none() {
        save_cursor(watches, key, reader, &mut seen, &mut statuses, now);
    }
    Ok((seen, statuses))
}
