use super::*;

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
