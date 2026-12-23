use super::*;

#[test]
fn every_request_and_the_types_it_holds_are_written() {
    let written = page_typescript().expect("exported");
    assert!(written.starts_with("// The types the dashboard sends atm"));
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
fn a_field_the_request_may_leave_out_is_optional_and_a_fixed_word_is_its_words() {
    let written = page_typescript().expect("exported");
    assert!(written.contains("summary?: string"), "{written}");
    assert!(written.contains("title: string"), "{written}");
    assert!(
        written.contains(r#"export type ReviewMode = "blocker" | "async" | "batch" | "none""#),
        "{written}"
    );
}
