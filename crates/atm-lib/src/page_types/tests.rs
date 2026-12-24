use super::*;

/// The types' TypeScript without its comments, as FNV-1a: a fingerprint that moves when a type does, and not when
/// only what a comment says changes.
fn types_fingerprint() -> u64 {
    let text = types_typescript().expect("exported");
    let code = text.lines().filter(|line| {
        let line = line.trim_start();
        !(line.starts_with("//") || line.starts_with("/*") || line.starts_with('*'))
    });
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for line in code {
        for byte in line.bytes().chain(*b"\n") {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}

/// ATM-1196: the requests and answers are the version of the change API they say. When this fails, a type the page
/// and atm exchange changed: move `API_VERSION` (atm-common's `api_version.rs`): its major for a change an older page
/// or atm can't read (a field removed, renamed or made required, a type changed), its minor for one it can (a field or
/// a request added). Then write the version and the new fingerprint here.
#[test]
fn the_types_are_the_api_version_they_say() {
    assert_eq!(
        (
            API_VERSION.to_string(),
            format!("{:016x}", types_fingerprint())
        ),
        ("4.4".to_string(), "25123aa0fe0ce1c6".to_string()),
        "a request or answer type changed: move API_VERSION, then update this test's version and fingerprint"
    );
}

#[test]
fn the_api_version_is_written() {
    let written = page_typescript().expect("exported");
    assert!(
        written.ends_with(&format!("export const API_VERSION = \"{API_VERSION}\";\n")),
        "{written}"
    );
}

#[test]
fn every_request_and_the_types_it_holds_are_written() {
    let written = page_typescript().expect("exported");
    assert!(written.starts_with("// What the dashboard and atm say to each other"));
    for name in [
        "NewTask",
        "StatusMove",
        "TaskEditRequest",
        "CommentRequest",
        "Customization",
        "ReviewOpening",
        "ReviewClosing",
        "ReviewTasks",
        "ReviewBaseline",
        "ReviewReopening",
        "Decision",
        "NewComment",
        "NewReply",
        "NewPoke",
        "CommentUpdate",
        "NewDraft",
        "DraftUpdate",
        // What they hold, brought with them
        "ReviewStart",
        "ChangeToReview",
        "DecisionKind",
        "Side",
        "InboxState",
        "ReviewMode",
    ] {
        assert!(
            written.contains(&format!("export type {name}")),
            "{name} is written"
        );
    }
}

#[test]
fn every_answer_and_the_types_it_holds_are_written() {
    let written = page_typescript().expect("exported");
    for name in [
        "WorkspaceList",
        "WorkspaceMembers",
        "WorkspaceProjects",
        "SprintViews",
        "ReleaseViews",
        // What they hold, brought with them
        "WorkspaceOverview",
        "ListedProject",
        "ProjectEntry",
        "ProjectListEntry",
        "RemoteListEntry",
        "ProjectSummary",
        "Board",
        "BoardCard",
        "ProgressOverview",
        "WorkingCopy",
    ] {
        assert!(
            written.contains(&format!("export type {name}")),
            "{name} is written"
        );
    }
}

#[test]
fn a_text_type_is_a_string_and_a_skipped_field_is_left_out() {
    let written = page_typescript().expect("exported");
    // A name, an ID or a time written as text is a string, never an object
    assert!(written.contains("agent: string | null"), "{written}");
    assert!(
        written.contains("export type WorkspaceId = string"),
        "{written}"
    );
    // What a record keeps for writing back isn't served
    assert!(!written.contains("layout:"), "{written}");
    assert!(!written.contains("layout?:"), "{written}");
}

#[test]
fn a_field_the_request_may_leave_out_is_optional_and_a_fixed_word_is_its_words() {
    let written = page_typescript().expect("exported");
    assert!(written.contains("summary?: string"), "{written}");
    assert!(written.contains("title: string"), "{written}");
    assert!(
        written.contains(r#"export type ReviewMode = "blocker" | "async" | "batch" | "none""#),
        "{written}"
    );
}
