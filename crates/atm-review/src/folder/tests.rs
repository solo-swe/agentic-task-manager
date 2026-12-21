//! The folder store's unit tests: how review folders are named, on values, and the store in a test's own task folder
//! (`folders`). With git and the file system's watcher, it is `integration_tests`.

mod committed;
mod folders;
mod places;

use super::{ReviewKey, folder_name, folder_number, review_key};
use crate::model::{ReviewId, ReviewRef};

// ATM-1113: what a reference is looked up by, so only those folders are read
#[test]
fn a_reference_is_looked_up_by_its_number_an_id_by_its_end_anything_else_everywhere() {
    let tag = |t: &str| Some(ReviewKey::IdTag(t.into()));
    for (reference, key) in [
        ("CR-7", Some(ReviewKey::Number(7))),
        ("CR-8.2", Some(ReviewKey::Number(8))),
        ("CR-0", Some(ReviewKey::Number(0))),
        ("0193a8f2-0000-7000-8000-000000003fa1", tag("3fa1")),
        ("0193A8F2-0000-7000-8000-000000003FA1", tag("3fa1")),
        ("CR-8.", None),
        ("CR-8.x", None),
        ("CR-x", None),
        ("CR-", None),
        ("CR-99999999999", None),
        ("CR-7-3fa1", None),
        ("cr-7", None),
        ("abc", None),
        ("", None),
    ] {
        assert_eq!(review_key(&ReviewRef(reference.into())), key, "{reference}");
    }
}

#[test]
fn a_folder_is_a_reviews_only_when_named_cr_its_number_and_four_lowercase_hex_digits() {
    for (name, number) in [
        ("CR-7-3fa1", Some(7)),
        ("CR-12-0000", Some(12)),
        ("CR-7-3FA1", None),
        ("CR-7-3fa", None),
        ("CR-7-3fa12", None),
        ("CR-7-3fg1", None),
        ("CR-x-3fa1", None),
        ("CR--3fa1", None),
        ("CR-7", None),
        ("cr-7-3fa1", None),
        ("counter.json", None),
        ("notes", None),
    ] {
        assert_eq!(folder_number(name), number, "{name}");
    }
    // A new folder's name is one of them: the number and the UUID's last four hex digits
    let id = ReviewId("0193a8f2-0000-7000-8000-000000003fa1".into());
    assert_eq!(folder_name(7, &id), "CR-7-3fa1");
    assert_eq!(folder_number(&folder_name(7, &id)), Some(7));
}
