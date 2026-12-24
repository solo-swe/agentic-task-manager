use std::num::NonZeroU32;

use super::*;

fn revision(name: &str) -> TaskRevision {
    TaskRevision {
        name: RevisionName::of(name),
        author: Some(Actor::named("claude:0f56a916")),
        at: Instant::parse("2026-12-24T09:00:00Z"),
        changed: Some(vec![RevisionField::of("status")]),
    }
}

#[test]
fn the_newest_are_kept_up_to_the_limit_saying_whether_more_are_left() {
    let all = || vec![revision("3"), revision("2"), revision("1")];
    for (limit, kept, more) in [
        (1, vec!["3"], true),
        (3, vec!["3", "2", "1"], false),
        (9, vec!["3", "2", "1"], false),
    ] {
        let page = TaskRevisions::newest(all(), NonZeroU32::new(limit).unwrap(), false);
        let names: Vec<&str> = page.revisions.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, kept, "{limit}");
        assert_eq!(page.more, more, "{limit}");
    }
    let none = TaskRevisions::newest(Vec::new(), NonZeroU32::MIN, true);
    assert_eq!(
        (none.revisions.len(), none.more, none.trimmed),
        (0, false, true)
    );
}

#[test]
fn a_revision_is_served_with_its_author_and_time_as_text() {
    let json = serde_json::to_value(revision("7:12")).unwrap();
    assert_eq!(
        json,
        serde_json::json!({
            "name": "7:12",
            "author": "claude:0f56a916",
            "at": "2026-12-24T09:00:00Z",
            "changed": ["status"]
        })
    );
}
