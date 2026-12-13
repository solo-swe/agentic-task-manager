//! The documents as they are served, for the tests that check what the viewer and the Documents page are given: each
//! read as a route makes it, the path and the revision it is given parsed first (so a path or a revision that isn't
//! one is refused as the route refuses it), and a document as the JSON the route sends.

use atm_common::{DocumentPath, FileStamp, ObjectId, Result};
use atm_vcs::Vcs;
use serde_json::Value;

pub(crate) fn read_document(vcs: Option<&Vcs>, path: &str) -> Result<Value> {
    crate::read_document(vcs, &DocumentPath::parse(path)?).map(|document| document.to_value())
}

pub(crate) fn read_document_at(vcs: Option<&Vcs>, revision: &str, path: &str) -> Result<Value> {
    let path = DocumentPath::parse(path)?;
    crate::read_document_at(vcs, &ObjectId::parse(revision)?, &path)
        .map(|document| document.to_value())
}

pub(crate) fn read_image(vcs: Option<&Vcs>, path: &str) -> Result<(Vec<u8>, &'static str)> {
    crate::read_image(vcs, &DocumentPath::parse(path)?)
}

pub(crate) fn read_image_at(
    vcs: Option<&Vcs>,
    revision: &str,
    path: &str,
) -> Result<(Vec<u8>, &'static str)> {
    let path = DocumentPath::parse(path)?;
    crate::read_image_at(vcs, &ObjectId::parse(revision)?, &path)
}

pub(crate) fn document_stamp(vcs: Option<&Vcs>, path: &str) -> Result<FileStamp> {
    crate::document_stamp(vcs, &DocumentPath::parse(path)?)
}

pub(crate) fn list_documents(vcs: Option<&Vcs>, query: &str) -> Result<Value> {
    crate::list_documents(vcs, query).map(|list| list.to_value())
}
