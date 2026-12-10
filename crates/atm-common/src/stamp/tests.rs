use std::path::Path;

use serde_json::json;

use super::{FileStamp, FolderStamp, Revision};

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
        json!(FolderStamp {
            files: 3,
            latest: modified
        }),
        json!([3, "1765000000123456789"])
    );
    assert_eq!(json!(None::<FileStamp>), json!(null));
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
}
