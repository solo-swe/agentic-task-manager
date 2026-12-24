use serde_json::json;

use super::SearchText;
use crate::Task;

fn search(text: &str) -> SearchText {
    SearchText::parse(text).unwrap_or_else(|e| panic!("{text:?}: {e}"))
}

const NAME: &str = "Fix the dashboard's timeline";
const DESCRIPTION: &str = "The board_view scrolls away; see ATM-1166 and the review page.";

#[test]
fn a_search_finds_whole_words_phrases_and_prefixes_by_ftss_rules() {
    let cases = [
        ("timeline", true),
        ("TIMELINE", true),
        ("dash", false),
        ("fix timeline", true),
        ("timeline review", false),
        ("timeline missing", false),
        ("dashboard s", true),
        ("dash*", true),
        ("dash *", true),
        ("time* fi*", true),
        ("time* scroll*", false),
        ("boards*", false),
        ("\"the review page\"", true),
        ("\"review the\"", false),
        ("\"timeline the\"", false),
        ("\"atm-1166\"", true),
        ("\"review pa\"*", true),
        ("board_view", true),
        ("view_board", false),
        ("review AND page", true),
        ("timeline AND review", false),
        ("timeline OR missing", true),
        ("missing OR absent", false),
        ("timeline NOT fix", false),
        ("timeline NOT missing", true),
        ("review NOT timeline", true),
        ("missing OR timeline NOT fix", false),
        ("missing timeline OR fix", true),
        ("(missing OR timeline) fix", true),
        ("missing or timeline", false),
        ("review and page", true),
        ("\"...\"", false),
    ];
    for (text, found) in cases {
        assert_eq!(
            search(text).matches(&[NAME, DESCRIPTION]),
            found,
            "{text:?}"
        );
    }
}

#[test]
fn a_task_is_found_by_its_name_description_labels_and_notes_texts() {
    let task: Task = serde_json::from_value(json!({
        "id": "T-1", "name": "Timeline", "description": "Scrolls away", "labels": ["urgent-fix", "ux"], "type": "bug",
        "notes": [
            {"kind": "note", "text": "Seen on macOS", "by": "claudette"},
            {"kind": "handoff", "text": "lexer left"}
        ]
    }))
    .unwrap();
    let cases = [
        ("timeline", true),
        ("scrolls", true),
        ("urgent", true),
        ("ux", true),
        ("urgent ux", true),
        ("\"urgent fix\"", true),
        ("\"fix ux\"", false),
        ("macos", true),
        ("seen lexer", true),
        ("\"macos lexer\"", false),
        ("claudette", false),
        ("handoff", false),
        ("bug", false),
        ("timeline urgent", false),
        ("urgent NOT ux", false),
    ];
    for (text, found) in cases {
        assert_eq!(search(text).finds(&task), found, "{text:?}");
    }
    let bare: Task = serde_json::from_value(json!({"id": "T-2"})).unwrap();
    assert!(!search("timeline").finds(&bare));
}

#[test]
fn a_text_that_isnt_a_search_is_refused_saying_why() {
    let cases = [
        ("", "needs a word"),
        ("   ", "needs a word"),
        ("ATM-1166", "\"ATM-1166\" searches for it as a phrase"),
        ("name:timeline", "has ':'"),
        ("\"timeline", "doesn't close"),
        ("(timeline", "parenthesis it doesn't close"),
        ("timeline)", "\")\" where an operator or a word goes"),
        ("OR timeline", "OR has nothing before it"),
        ("timeline OR", "ends where a word goes"),
        ("NOT timeline", "NOT has nothing before it"),
        ("timeline AND", "ends where a word goes"),
        ("*", "\"*\" where a word goes"),
        ("NEAR(a b)", "NEAR"),
    ];
    for (text, says) in cases {
        let refused = SearchText::parse(text).unwrap_err();
        assert!(
            matches!(refused, crate::Error::Invalid(_)) && refused.to_string().contains(says),
            "{text:?}: {refused}"
        );
    }
}

#[test]
fn a_search_keeps_its_text_as_given() {
    let text = "dash* \"the review\" OR \"say \"\"hi\"\"\"";
    let parsed = search(text);
    assert_eq!(parsed.as_str(), text);
    assert_eq!(parsed.to_string(), text);
    assert!(parsed.matches(&["say \"hi\" there"]));
    assert!(search("near").matches(&["near here"]));
}
