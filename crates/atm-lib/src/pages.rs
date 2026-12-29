use atm_common::Result;
use atm_db::{Dao, Query};

/// Every record of `dao` that `query` matches, in its order, read page after page.
///
/// # Errors
/// When a page can't be read.
pub fn every<T, D: Dao<T>>(dao: &D, query: &Query) -> Result<Vec<T>> {
    let mut records = Vec::new();
    let mut after = None;
    loop {
        let page = dao.list(query, after.as_ref())?;
        records.extend(page.entries);
        match page.next {
            Some(next) => after = Some(next),
            None => return Ok(records),
        }
    }
}
