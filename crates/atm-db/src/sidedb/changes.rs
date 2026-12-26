use atm_common::{ChangeCursor, Result};
use sidedb::{ChangesQuery, Cursor, Database, Item, Update};

use super::failed;
use crate::record_query::{Change, ChangeBatch};

pub(super) fn cursor_of(db: &impl Database) -> Result<ChangeCursor> {
    let cursor = db.cursor().map_err(|e| failed(&e))?;
    Ok(ChangeCursor::of_text(cursor.to_string()))
}

pub(super) fn changes_of<T, Id>(
    db: &impl Database,
    kinds: &[&str],
    since: &ChangeCursor,
    decode: impl Fn(&Item) -> Option<T>,
    id_of: impl Fn(&T) -> Option<Id>,
) -> Result<ChangeBatch<T, Id>> {
    let now = cursor_of(db)?;
    let Ok(from) = since.as_str().parse::<Cursor>() else {
        return Ok(ChangeBatch {
            changes: vec![Change::Reset],
            cursor: now,
        });
    };
    let mut changes = Vec::new();
    for kind in kinds {
        let query = ChangesQuery::new().since(from).kind(*kind);
        for update in db.changes(&query).map_err(|e| failed(&e))? {
            let change = match update.map_err(|e| failed(&e))? {
                Update::Item { item, .. } => match decode(&item) {
                    Some(record) if item.is_deleted() => {
                        id_of(&record).map_or(Change::Reset, Change::Removed)
                    }
                    Some(record) => Change::Kept(record),
                    None => continue,
                },
                Update::Removed { .. } | Update::Reset { .. } => Change::Reset,
                _ => continue,
            };
            changes.push(change);
        }
    }
    Ok(ChangeBatch {
        changes,
        cursor: now,
    })
}
