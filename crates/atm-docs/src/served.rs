//! The documents as they are served, for the tests that check what the viewer and the Documents page are given: each
//! read, as the JSON a route sends.

use atm_common::Result;
use atm_vcs::Vcs;
use serde_json::Value;

pub(crate) fn read_document(vcs: Option<&Vcs>, path: &str) -> Result<Value> {
    crate::read_document(vcs, path).map(|document| document.to_value())
}

pub(crate) fn read_document_at(vcs: Option<&Vcs>, revision: &str, path: &str) -> Result<Value> {
    crate::read_document_at(vcs, revision, path).map(|document| document.to_value())
}

pub(crate) fn list_documents(vcs: Option<&Vcs>, query: &str) -> Result<Value> {
    crate::list_documents(vcs, query).map(|list| list.to_value())
}
