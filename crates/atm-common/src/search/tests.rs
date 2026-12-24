//! A search's text: what it finds in fields, by FTS5's rules, and the texts it refuses, each saying why.

use serde_json::json;

use super::SearchText;
use crate::Task;

fn search(text: &str) -> SearchText {
    SearchText::parse(text).unwrap_or_else(|e| panic!("{text:?}: {e}"))
}

const NAME: &str = "Fix the dashboard's timeline";
const DESCRIPTION: &str = "The board_view scrolls away; see ATM-1166 and the review page.";

/// Each case: a text, and whether it finds a task named [`NAME`] described as [`DESCRIPTION`]
#[test]
fn a_search_finds_whole_words_phrases_and_prefixes_by_ftss_rules() {
    let cases = [
        // Words: whole, in any case, all required, in one field
        ("timeline", true),
        ("TIMELINE", true),
        ("dash", false),
        ("fix timeline", true),
        ("timeline review", false),
        ("timeline missing", false),
        ("dashboard s", true),
        // Prefixes
        ("dash*", true),
        ("dash *", true),
        ("time* fi*", true),
        ("time* scroll*", false),
        ("boards*", false),
        // Phrases: words that follow each other, within one field
        ("\"the review page\"", true),
        ("\"review the\"", false),
        ("\"timeline the\"", false),
        ("\"atm-1166\"", true),
        ("\"review pa\"*", true),
        // `_` splits a bare word into a phrase, as FTS5's tokenizer does
        ("board_view", true),
        ("view_board", false),
        // Operators, within one field: NOT tightest, then AND, then OR; in capitals only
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
        // A phrase of no word finds nothing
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
    // Each case: a search, and whether the task is found (ATM-1229: as sidedb's index answers it)
    let cases = [
        ("timeline", true),
        ("scrolls", true),
        ("urgent", true),
        ("ux", true),
        // A list's entries each with some of the words; a phrase within one entry
        ("urgent ux", true),
        ("\"urgent fix\"", true),
        ("\"fix ux\"", false),
        ("macos", true),
        ("seen lexer", true),
        ("\"macos lexer\"", false),
        // A note's author and kind aren't searched, nor the type
        ("claudette", false),
        ("handoff", false),
        ("bug", false),
        // Each field alone
        ("timeline urgent", false),
        ("urgent NOT ux", false),
    ];
    for (text, found) in cases {
        assert_eq!(search(text).finds(&task), found, "{text:?}");
    }
    let bare: Task = serde_json::from_value(json!({"id": "T-2"})).unwrap();
    assert!(!search("timeline").finds(&bare));
}

/// Each case: a text FTS5 can't read, or with nothing to find, and what the refusal says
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
    // NEAR without a parenthesis is a word
    assert!(search("near").matches(&["near here"]));
}
