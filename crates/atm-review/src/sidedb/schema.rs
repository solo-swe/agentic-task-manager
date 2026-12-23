//! The reviews' database schema, the first version: each kind's fields are those of its item's type
//! ([`super::items`]), so the types are the one source. Each of a review's parts names its review by its ID
//! ([`OF_REVIEW`]), indexed, so a review is read with its parts by one query a kind. A change to it is a lens from
//! the version before.

use atm_common::field_names;
use sidedb::{FieldType, KindSchema, SchemaChange};

use super::items::{ChainFields, CommentFields, ReviewFields, RewriteFields, RoundFields};

/// The database a project's reviews are kept in when its configuration names none: their own, beside the tasks'.
pub const DEFAULT_DATABASE: &str = "atm-reviews";

/// A review, code or live: what it says about itself.
pub const REVIEW: &str = "review";
/// A round of a code review: its commit and its author's note.
pub const ROUND: &str = "round";
/// A chain of comments: where it is, its resolution, and its first comment.
pub const CHAIN: &str = "chain";
/// A reply in a chain, a draft among them.
pub const COMMENT: &str = "comment";
/// A history rewrite atm recorded, by its name.
pub const REWRITE: &str = "rewrite";

/// The field each of a review's parts names its review by: the review's ID.
pub const OF_REVIEW: &str = "review";

/// The fields merged character by character, by kind: a review's summary and a comment's body (a chain's first
/// comment's is its chain's), which two people may edit apart. Every other field is kept whole.
const TEXT_FIELDS: [(&str, &str); 3] = [(REVIEW, "summary"), (CHAIN, "body"), (COMMENT, "body")];

/// Whether `field` of a `kind` item is text, merged character by character.
#[must_use]
pub fn is_text(kind: &str, field: &str) -> bool {
    TEXT_FIELDS.contains(&(kind, field))
}

/// The kind `kind` of items: `fields`, `indexed` among them.
fn kind_schema(kind: &str, fields: &[&str], indexed: &[&str]) -> KindSchema {
    let mut schema = KindSchema::new();
    for &field in fields {
        let type_of = if is_text(kind, field) {
            FieldType::Text
        } else {
            FieldType::Scalar
        };
        schema = schema.field(field, type_of);
    }
    for &field in indexed {
        schema = schema.index(field);
    }
    schema
}

/// The reviews' schema, the first version: what a new database of reviews is created with.
#[must_use]
pub fn schema() -> SchemaChange {
    SchemaChange::first()
        .kind(
            REVIEW,
            kind_schema(
                REVIEW,
                field_names::<ReviewFields>(),
                &["id", "number", "status"],
            ),
        )
        .kind(
            ROUND,
            kind_schema(ROUND, field_names::<RoundFields>(), &[OF_REVIEW]),
        )
        .kind(
            CHAIN,
            kind_schema(CHAIN, field_names::<ChainFields>(), &[OF_REVIEW]),
        )
        .kind(
            COMMENT,
            kind_schema(COMMENT, field_names::<CommentFields>(), &[OF_REVIEW]),
        )
        .kind(
            REWRITE,
            kind_schema(REWRITE, field_names::<RewriteFields>(), &["id"]),
        )
}

#[cfg(test)]
mod tests;
