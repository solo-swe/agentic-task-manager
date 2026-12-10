//! A project's stats, progress and forecast (ATM-722, docs/multi-project-api.md §2.5a), for a slice of its tasks and a
//! period: atm-lib's rules, which the dashboard draws.

use std::collections::BTreeSet;

use atm_common::Error;
use atm_lib::stats::StatsQuery;
use atm_lib::workspaces::Member;
use axum::response::Response;
use serde_json::json;

use super::query::Query;
use super::{error_response, now_of, ok_json, stamped};

/// The stats a route's query asks for: `tasks` the slice (IDs or keys, comma-separated or repeated; none, the whole
/// project), `from` and `to` the period (ms since 1970).
///
/// # Errors
/// `Invalid` for a period's end that isn't a whole number, or one before its start.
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

/// `GET …/projects/<p>/stats`: atm-lib's stats for the query's slice and period. Not cached: the figures run to now
/// (work going on, time idle since the last).
pub(super) fn get_stats(project: &Member, query: &Query) -> Response {
    match stats_query(query).and_then(|q| project.stats(&q)) {
        Ok(stats) => ok_json(&stamped(json!(stats), now_of(project)), None),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
