use std::collections::BTreeSet;

use atm_common::Error;
use atm_lib::stats::StatsQuery;
use atm_lib::workspaces::Member;
use axum::response::Response;

use super::query::Query;
use super::{error_response, now_of, ok_json, stamped};

pub(super) fn stats_query(query: &Query) -> atm_common::Result<StatsQuery> {
    let mut tasks: Option<BTreeSet<String>> = None;
    let (mut from, mut to) = (None, None);
    for (name, value) in query.pairs() {
        match name {
            "tasks" => tasks.get_or_insert_default().extend(
                value
                    .split(',')
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .map(String::from),
            ),
            "from" | "to" => {
                let at: i64 = value.parse().map_err(|_| {
                    Error::Invalid(format!("{name}: a time in ms since 1970, not {value}"))
                })?;
                *(if name == "from" { &mut from } else { &mut to }) = Some(at);
            }
            _ => {}
        }
    }
    if let (Some(from), Some(to)) = (from, to)
        && to < from
    {
        return Err(Error::Invalid(format!("to ({to}) is before from ({from})")));
    }
    Ok(StatsQuery { tasks, from, to })
}

pub(super) fn get_stats(project: &Member, query: &Query) -> Response {
    match stats_query(query).and_then(|q| project.stats(&q)) {
        Ok(stats) => ok_json(&stamped(stats, now_of(project)), None),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
