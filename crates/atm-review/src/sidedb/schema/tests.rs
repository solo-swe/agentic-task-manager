//! The reviews' schema: each kind's fields its item type's, which fields merge as text, and sidedb taking it for a
//! new database.

use sidedb::{InMemoryRepository, Repository};

use super::*;

#[test]
fn each_kinds_fields_are_its_item_types() {
    let review = field_names::<ReviewFields>();
    for field in ["id", "number", "kind", "status", "covers", "baseline"] {
        assert!(review.contains(&field), "{field} in {review:?}");
    }
    assert_eq!(
        field_names::<RoundFields>(),
        ["review", "number", "version", "note", "by", "at"]
    );
    let chain = field_names::<ChainFields>();
    for field in [
        "review", "id", "anchor", "made_in", "comment", "body", "state",
    ] {
        assert!(
            chain.contains(&field),
            "{field} in {chain:?}: a chain holds its first comment"
        );
    }
    assert_eq!(
        field_names::<CommentFields>(),
        [
            "review", "chain", "id", "kind", "author", "body", "state", "at"
        ]
    );
    assert_eq!(field_names::<RewriteFields>(), ["id", "rewrite"]);
    // Each of a review's parts names it by the one field
    for part in [
        field_names::<RoundFields>(),
        field_names::<ChainFields>(),
        field_names::<CommentFields>(),
    ] {
        assert!(part.contains(&OF_REVIEW));
    }
}

#[test]
fn a_summary_and_a_comments_body_merge_as_text_and_nothing_else() {
    assert!(is_text(REVIEW, "summary"));
    assert!(is_text(CHAIN, "body"), "its first comment's");
    assert!(is_text(COMMENT, "body"));
    for (kind, field) in [
        (REVIEW, "title"),
        (REVIEW, "body"),
        (COMMENT, "summary"),
        (ROUND, "note"),
        (CHAIN, "snippet"),
    ] {
        assert!(!is_text(kind, field), "{kind}.{field}");
    }
}

#[test]
fn sidedb_takes_the_schema_for_a_new_database() {
    let repo = InMemoryRepository::new();
    repo.create_with(DEFAULT_DATABASE)
        .schema(&schema())
        .build()
        .unwrap();
}
