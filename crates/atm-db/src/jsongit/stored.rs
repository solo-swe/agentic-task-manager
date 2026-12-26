use atm_common::ids::LEGACY_FORMAT;
use atm_common::{Kind, ProjectRecord, Result, StatusId, Vocabulary};
use serde::Deserialize;
use serde_json::Value;

/// A file's format (ADR-007 §6): `meta.format`, or [`LEGACY_FORMAT`] when it has none. None when `meta.format` isn't a
/// whole number of at least 1.
#[must_use]
pub fn file_format(document: &Value) -> Option<u64> {
    match document.get("meta").and_then(|m| m.get("format")) {
        None => Some(LEGACY_FORMAT),
        Some(v) => v.as_u64().filter(|n| *n >= 1),
    }
}

/// The vocabularies of a task file's document (`meta`, or none when it isn't an object).
///
/// # Errors
/// When `meta` defines something that can't work; the message names it.
pub fn vocabulary_of(document: &Value) -> Result<Vocabulary> {
    let settings = document
        .get("meta")
        .filter(|meta| meta.is_object())
        .and_then(|meta| {
            <ProjectRecord as Deserialize>::deserialize(&serde_json::json!({ "meta": meta })).ok()
        })
        .unwrap_or_default();
    Vocabulary::of_record(&settings)
}

/// The kind of a stored status, as [`Vocabulary::kind_of_status`] reads it; any value that isn't a status ID has none.
#[must_use]
pub fn kind_of(vocab: &Vocabulary, status: Option<&Value>) -> Option<Kind> {
    vocab.kind_of_status(&StatusId::parse(status?.as_str()?).ok()?)
}

/// A stored value as a line of text names it: a text as it is, anything else as its JSON (`7`, `null`, `["a"]`).
#[must_use]
pub fn as_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests;
