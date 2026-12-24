use atm_common::json_text::to_json;
use atm_common::{DocumentPath, FileStamp, ObjectId};
use atm_lib::workspaces::Member;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;

use super::query::Query;
use super::{IMAGE_HEADERS, error_response, etag, not_modified, ok_json, unchanged};
use crate::send;

fn revision(query: &Query) -> atm_common::Result<Option<ObjectId>> {
    query.first("at").map(ObjectId::parse).transpose()
}

pub(super) fn get_document(project: &Member, query: &Query, request: &HeaderMap) -> Response {
    let path = query.parameter("path");
    let at = match revision(query) {
        Ok(at) => at,
        Err(e) => return error_response(&e),
    };
    let Some(at) = at else {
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
    let tag = etag(&("document-at", VERSION, &at, &path));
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

fn get_working_document(project: &Member, path: &DocumentPath, request: &HeaderMap) -> Response {
    let version = match project.document_version(path) {
        Ok(version) => version,
        Err(e) => return error_response(&e),
    };
    let tag = etag(&("document", version, project.head()));
    if unchanged(request, &tag) {
        return not_modified(&tag, &[]);
    }
    match project.document(path) {
        Ok(document) => ok_json(&document, Some(&tag)),
        Err(e) => error_response(&e),
    }
}

fn list_documents(project: &Member, q: &str, request: &HeaderMap) -> Response {
    let stamp = project.documents_stamp().ok().flatten();
    let tag = stamp.map(|stamp| etag(&("documents", stamp, q)));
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

const KEPT: (&str, &str) = ("Cache-Control", "private, max-age=31536000, immutable");

const VERSION: &str = env!("CARGO_PKG_VERSION");

const IMAGE_KEPT: [(&str, &str); 3] = [IMAGE_HEADERS[0], IMAGE_HEADERS[1], KEPT];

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
        let tag = etag(&("image-at", VERSION, &at, &path));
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
