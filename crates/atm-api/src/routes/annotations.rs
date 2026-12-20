//! What is behind a project's lines (ADR-018 §4.8, ATM-1133, docs/multi-project-api.md §2.6): the tasks that wrote
//! them, the reviews and rounds they went through, and the comments on them, through atm-lib, as the user.

use atm_common::{ObjectId, ProjectPath};
use atm_lib::reviews::{CommitId, FileVersion, LineAnnotation, ShownFile, line_range};
use atm_lib::workspaces::Member;
use axum::response::Response;
use serde::Serialize;

use super::query::Query;
use super::{error_response, ok_json};

/// A range's lines, each in full.
#[derive(Serialize)]
struct LineAnnotations {
    lines: Vec<LineAnnotation>,
}

/// The file the query names: `path` as commit `at` has it (a full object ID only, as `documents?at=`: never a name
/// git would work out), else as the working copy has it.
fn shown(query: &Query) -> atm_common::Result<ShownFile> {
    let path = ProjectPath::parse(query.parameter("path"))?;
    Ok(match query.first("at").map(ObjectId::parse).transpose()? {
        Some(commit) => ShownFile::Commit(FileVersion {
            commit: CommitId::new(commit),
            path,
        }),
        None => ShownFile::Working(path),
    })
}

/// `GET …/projects/<p>/annotations?path=[&at=<commit>][&lines=<first>-<last>]`: with `lines`, each of them in full
/// (`{lines}`: its task, the commits that changed it, the review rounds it went through, the chains on it); without,
/// every line of the file at a glance. Never cached: a comment or a round anywhere changes it.
pub(super) fn get_annotations(project: &Member, query: &Query) -> Response {
    let shown = match shown(query) {
        Ok(shown) => shown,
        Err(e) => return error_response(&e),
    };
    let answer = match query.first("lines") {
        Some(lines) => line_range(lines)
            .and_then(|lines| project.annotated_lines(&shown, lines))
            .map(|lines| ok_json(&LineAnnotations { lines }, None)),
        None => project
            .annotated_file(&shown)
            .map(|file| ok_json(&file, None)),
    };
    answer.unwrap_or_else(|e| error_response(&e))
}

#[cfg(test)]
mod tests;
