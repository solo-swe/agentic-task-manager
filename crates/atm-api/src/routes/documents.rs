//! A project's files for the document viewer (docs/multi-project-api.md §2.6): through atm-lib (atm-docs), which
//! checks the path and reads the file from the working copy.

use atm_common::json_text::to_json;
use atm_common::{DocumentPath, FileStamp, ObjectId};
use atm_lib::workspaces::Member;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde_json::json;

use super::query::Query;
use super::{IMAGE_HEADERS, error_response, etag, not_modified, ok_json, unchanged};
use crate::send;

/// The revision `at=` names, if any: a full object ID only, as a round records its sides (ATM-671, audit H6), never a
/// name or an expression git would work out (`:/<regex>` searches every commit's message).
fn revision(query: &Query) -> atm_common::Result<Option<ObjectId>> {
    query.first("at").map(ObjectId::parse).transpose()
}

/// `GET …/projects/<p>/documents?path=`: a file as the viewer shows it (its JSON). The `ETag` is the file's size and
/// mtime and the current commit (which it names), so the viewer's poll gets a 304 without the file being read again.
/// With `&at=<revision>`, the file as that commit or tree has it (a review round's side). Named by its full object
/// ID, it never changes, so the browser keeps it (ATM-587: a round's sides aren't asked for again when a far file is
/// made again, or the review is opened again): tagged by the revision and the path, a 304 without reading anything.
/// Any other revision (`HEAD`, a branch, a short ID) can move: refused.
pub(super) fn get_document(project: &Member, query: &Query, request: &HeaderMap) -> Response {
    let path = query.parameter("path");
    let at = match revision(query) {
        Ok(at) => at,
        Err(e) => return error_response(&e),
    };
    let Some(at) = at else {
        // No path (and no revision, which names a document): the project's documents (ATM-765,
        // docs/documents-design.md §5)
        if path.is_empty() {
            return list_documents(project, query.parameter("q"), request);
        }
        return match DocumentPath::parse(path) {
            Ok(path) => get_working_document(project, &path, request),
            Err(e) => error_response(&e),
        };
    };
    let path = match DocumentPath::parse(path) {
        Ok(path) => path,
        Err(e) => return error_response(&e),
    };
    // atm's version in the tag (ATM-672, audit H9): another atm may answer the same revision otherwise
    let tag = etag(&json!(["document-at", VERSION, at, path]));
    if unchanged(request, &tag) {
        return not_modified(&tag, &[KEPT]);
    }
    match project.document_at(&path, &at) {
        Ok(document) => send(
            StatusCode::OK,
            to_json(&document).into_bytes(),
            "application/json",
            Some(&tag),
            &[KEPT],
        ),
        Err(e) => error_response(&e),
    }
}

/// The document at `path` in the working copy, tagged by its version and the commit.
fn get_working_document(project: &Member, path: &DocumentPath, request: &HeaderMap) -> Response {
    let version = match project.document_version(path) {
        Ok(version) => version,
        Err(e) => return error_response(&e),
    };
    let tag = etag(&json!(["document", version, project.head()]));
    if unchanged(request, &tag) {
        return not_modified(&tag, &[]);
    }
    match project.document(path) {
        Ok(document) => ok_json(&document, Some(&tag)),
        Err(e) => error_response(&e),
    }
}

/// `GET …/projects/<p>/documents` without `path` (`?q=` names some: titles and paths): the project's documents, its
/// submodules, and how many more there were past the cap (`{documents, submodules, more}`). The `ETag` is what the
/// listing is made from (the files git lists, their versions, the commit) and the query, so the page's poll gets a 304
/// without the listing being made again; a project without git isn't tagged.
fn list_documents(project: &Member, q: &str, request: &HeaderMap) -> Response {
    let tag = match project.documents_stamp() {
        Ok(stamp) => stamp.map(|stamp| etag(&json!(["documents", stamp, q]))),
        Err(e) => return error_response(&e),
    };
    if let Some(tag) = &tag
        && unchanged(request, tag)
    {
        return not_modified(tag, &[]);
    }
    match project.documents(q) {
        Ok(listing) => ok_json(&listing, tag.as_deref()),
        Err(e) => error_response(&e),
    }
}

/// What a file at a full object ID is sent with: this browser only, for a year, never asked again. Kept per atm
/// version (ATM-672, audit H9): the page asks for it with its version (`&v=`, `lib/api/http.ts`), so another atm's
/// answer is another address, and the tag names the version too
const KEPT: (&str, &str) = ("Cache-Control", "private, max-age=31536000, immutable");

/// atm's version, which an answer kept for good is tagged with
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What an image at a full object ID is sent with: sandboxed, and kept as a document at one is
const IMAGE_KEPT: [(&str, &str); 3] = [IMAGE_HEADERS[0], IMAGE_HEADERS[1], KEPT];

/// `GET …/projects/<p>/files?path=`: an image's bytes (whose bytes match its type), sandboxed. The `ETag` is the
/// file's size and mtime. With `&at=<revision>`, the image as that commit or tree has it (a review's image file's
/// sides, ATM-689), kept by the browser as `documents?at=` is.
pub(super) fn get_file(project: &Member, query: &Query, request: &HeaderMap) -> Response {
    let at = match revision(query) {
        Ok(at) => at,
        Err(e) => return error_response(&e),
    };
    let path = match DocumentPath::parse(query.parameter("path")) {
        Ok(path) => path,
        Err(e) => return error_response(&e),
    };
    if let Some(at) = at {
        let tag = etag(&json!(["image-at", VERSION, at, path]));
        if unchanged(request, &tag) {
            return not_modified(&tag, &IMAGE_KEPT);
        }
        return match project.image_at(&path, &at) {
            Ok((data, content_type)) => {
                send(StatusCode::OK, data, content_type, Some(&tag), &IMAGE_KEPT)
            }
            Err(e) => error_response(&e),
        };
    }
    let FileStamp { size, modified } = match project.document_version(&path) {
        Ok(version) => version,
        Err(e) => return error_response(&e),
    };
    let tag = format!("\"{size:x}-{modified:x}\"");
    if unchanged(request, &tag) {
        return not_modified(&tag, &IMAGE_HEADERS);
    }
    match project.image(&path) {
        Ok((data, content_type)) => send(
            StatusCode::OK,
            data,
            content_type,
            Some(&tag),
            &IMAGE_HEADERS,
        ),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
