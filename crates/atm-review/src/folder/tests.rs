//! The folder store's unit tests: how review folders are named, on values, and the store in a test's own task folder
//! (`folders`). With git and the file system's watcher, it is `integration_tests`.

mod folders;
mod places;

use super::{folder_name, folder_number};
use crate::model::ReviewId;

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
