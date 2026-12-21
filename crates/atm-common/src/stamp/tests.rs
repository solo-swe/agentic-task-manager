use std::path::Path;

use serde_json::json;

use super::{FileStamp, Revision};

#[test]
fn a_files_stamp_is_its_size_and_time_and_none_without_one() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let stamp = FileStamp::of(&file).expect("the crate's manifest");
    assert_eq!(stamp.size, std::fs::metadata(&file).unwrap().len());
    assert!(stamp.modified > 0);
    assert_eq!(
        FileStamp::of(&file),
        Some(stamp),
        "the same while unwritten"
    );
    assert_eq!(FileStamp::of(&file.with_file_name("no-such-file")), None);
}

#[test]
fn a_stamp_is_served_as_a_pair_with_its_time_as_text() {
    // A time past what a JSON number holds exactly is kept whole
    let modified = 1_765_000_000_123_456_789_u128;
    assert_eq!(
        json!(FileStamp { size: 12, modified }),
        json!([12, "1765000000123456789"])
    );
    assert_eq!(
        json!(Revision::of_folder(3, modified)),
        json!("3-1765000000123456789")
    );
    assert_ne!(
        Revision::of_folder(3, modified),
        Revision::of_folder(4, modified)
    );
    assert_eq!(json!(None::<FileStamp>), json!(null));
}

/// The time a file was written, to the second; 1970 without one, the latest time atm counts past its range
#[test]
fn a_files_stamp_says_when_it_was_written_to_the_second() {
    let at = |modified| FileStamp { size: 1, modified }.modified_at().to_string();
    assert_eq!(at(1_765_000_000_999_999_999), "2025-12-06T05:46:40Z");
    assert_eq!(at(0), "1970-01-01T00:00:00Z");
    assert_eq!(
        FileStamp {
            size: 1,
            modified: u128::MAX
        }
        .modified_at(),
        crate::Instant::from_unix_seconds(i64::MAX)
    );
}

#[test]
fn a_revision_changes_with_what_it_is_made_from_and_is_served_as_text() {
    let file = |size, modified| Revision::of_file(FileStamp { size, modified });
    assert_eq!(file(12, 7), file(12, 7));
    assert_ne!(file(12, 7), file(13, 7), "the size");
    assert_ne!(file(12, 7), file(12, 8), "the time");
    assert_eq!(json!(file(12, 7)), json!("12-7"));
    assert_ne!(Revision::counted(1), Revision::counted(2));
    assert_eq!(json!(Revision::counted(3)), json!("3"));
    // Text of the same size differs
    assert_eq!(
        Revision::of_text("{\"a\":1}"),
        Revision::of_text("{\"a\":1}")
    );
    assert_ne!(
        Revision::of_text("{\"a\":1}"),
        Revision::of_text("{\"a\":2}")
    );
    assert_eq!(json!(Revision::of_text("")), json!("da39a3ee5e6b4b0d"));
    // One given back is the one served
    assert_eq!(
        Revision::from_client("da39a3ee5e6b4b0d"),
        Revision::of_text("")
    );
}
