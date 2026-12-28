use super::*;

fn types_fingerprint() -> u64 {
    let text = types_typescript().expect("exported");
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in code_without_comments(&text)
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn code_without_comments(text: &str) -> String {
    let mut code = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("/*") {
        code.push_str(&rest[..at]);
        rest = rest[at..]
            .find("*/")
            .map_or("", |end| &rest[at + end + 2..]);
    }
    code.push_str(rest);
    code.lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_types_are_the_api_version_they_say() {
    assert_eq!(
        (
            API_VERSION.to_string(),
            format!("{:016x}", types_fingerprint())
        ),
        ("5.11".to_string(), "144d23988cb9c68b".to_string()),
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
        "KanbanPage",
        "ProjectHeading",
        "KanbanColumn",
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
    assert!(written.contains("agent: string | null"), "{written}");
    assert!(
        written.contains("export type WorkspaceId = string"),
        "{written}"
    );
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
