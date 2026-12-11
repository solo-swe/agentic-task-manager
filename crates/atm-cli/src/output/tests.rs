//! How atm prints for people: control characters and styles cleaned, tables laid out and cut, text wrapped, sections, and the styles of statuses and priorities.

use super::*;

fn table() -> Table {
    let mut t = Table::new().cut(1);
    t.row(vec!["T-1".into(), "A short name".into(), "ux".into()]);
    t.row(vec![
        "T-10".into(),
        "A much longer name that goes on and on".into(),
        "".into(),
    ]);
    t
}

/// ATM-679 (audit C9): what reaches a terminal has no control character but the line ends and tabs, and no
/// invisible format character (a right-to-left override makes a line read backwards); plain text is borrowed
#[test]
fn clean_drops_control_and_invisible_format_characters() {
    let cases = [
        (
            "Plain text, ünïcode and emoji 🙂",
            "Plain text, ünïcode and emoji 🙂",
        ),
        ("two\nlines\tand a tab", "two\nlines\tand a tab"),
        ("a\rb\u{7}c", "abc"),
        ("evil\u{202e}txt.exe", "eviltxt.exe"),
        ("\u{2066}isolated\u{2069}", "isolated"),
        ("zero\u{200b}width\u{200d}joiner\u{feff}", "zerowidthjoiner"),
        ("soft\u{ad}hyphen\u{2060}", "softhyphen"),
        (
            "marks \u{200e}\u{200f} and \u{202a}\u{202b}\u{202c}\u{202d}",
            "marks  and ",
        ),
    ];
    for (text, printed) in cases {
        assert_eq!(clean(text), printed, "{text:?}");
    }
    assert!(matches!(clean("as it is"), std::borrow::Cow::Borrowed(_)));
}

#[test]
fn columns_are_padded_to_the_widest_and_the_last_is_not() {
    assert_eq!(
        table().lines_at(None),
        [
            "T-1   A short name                            ux",
            "T-10  A much longer name that goes on and on",
        ]
    );
}

#[test]
fn on_a_terminal_the_cut_column_shrinks_to_fit_with_an_ellipsis() {
    let lines = table().lines_at(Some(30));
    assert_eq!(lines[0], "T-1   A short name          ux");
    assert_eq!(lines[1], "T-10  A much longer name …");
    assert!(lines.iter().all(|l| l.chars().count() <= 30));
}

#[test]
fn a_cut_column_keeps_a_minimum_and_counts_characters_not_bytes() {
    assert_eq!(cut_to("“quoted” text…", 5), "“quo…");
    assert_eq!(chars(&cut_to("abcdefghijklmnopqrstuvwxyz", 16)), 16);
    let lines = table().lines_at(Some(5));
    assert!(lines[1].contains('…'));
}

#[test]
fn empty_columns_take_no_room_and_indent_applies() {
    let mut t = Table::new().indent(2);
    t.row(vec!["a".into(), "".into(), "b".into()]);
    assert_eq!(t.lines_at(None), ["  a  b"]);
}

#[test]
fn wrap_breaks_at_spaces_and_keeps_the_indent() {
    assert_eq!(
        wrap("    one two three four", Some(14)),
        ["    one two", "    three four"]
    );
    assert_eq!(wrap("one two", None), ["one two"]);
    assert_eq!(
        wrap("averyveryverylongword x", Some(5)),
        ["averyveryverylongword", "x"]
    );
}

#[test]
fn an_empty_section_is_left_out() {
    assert_eq!(
        section("Blocked", Vec::new(), Some(0)),
        Vec::<String>::new()
    );
    assert_eq!(
        section("Blocked", vec!["  T-1".into()], Some(1)),
        ["", "Blocked (1)", "  T-1"]
    );
}

#[test]
fn priorities_are_styled_by_their_place() {
    assert_ne!(priority_style(Some(0), 4), Style::new());
    assert_ne!(priority_style(Some(1), 4), Style::new());
    assert_eq!(priority_style(Some(2), 4), Style::new());
    assert_eq!(priority_style(Some(3), 4), DIM);
    assert_eq!(priority_style(None, 4), Style::new());
    assert_eq!(priority_style(Some(0), 1), Style::new());
}

#[test]
fn nothing_is_styled_unless_styling_is_on() {
    // The tests never call init: styling stays off, as in a pipe
    assert_eq!(paint(HEADING, "x"), "x");
    assert_eq!(error_prefix(), "error:");
    assert_eq!(warning_prefix(), "warning:");
}

/// With styling on, a text gets its style and ends it; an empty text or a plain style gets none
#[test]
fn with_styling_on_text_is_painted_in_its_style() {
    assert_eq!(painted(HEADING, "x", true), "\u{1b}[1mx\u{1b}[0m");
    assert_eq!(painted(HEADING, "", true), "");
    assert_eq!(painted(Style::new(), "x", true), "x");
    assert_eq!(painted(HEADING, "x", false), "x");
}

/// With styling on, atm's own SGR sequences stay (in task text too: they can only color); any other sequence goes,
/// its text staying plain; with styling off, every one goes
#[test]
fn with_styling_on_only_atms_own_styles_stay() {
    for (text, styled) in [
        ("\u{1b}[1;31mred\u{1b}[0m", "\u{1b}[1;31mred\u{1b}[0m"),
        ("\u{1b}[mreset\u{1b}[39;49m", "\u{1b}[mreset\u{1b}[39;49m"),
        ("\u{1b}[5mblink", "[5mblink"),
        ("\u{1b}[8;31mhidden", "[8;31mhidden"),
        ("\u{1b}[2Jclear", "[2Jclear"),
        ("\u{1b}]52;c;aGk=\u{7}", "]52;c;aGk="),
        ("\u{1b}[31", "[31"),
    ] {
        assert_eq!(clean_styled(text, true), styled, "{text:?}");
    }
    assert_eq!(clean_styled("\u{1b}[1mbold", false), "[1mbold");
}

/// `--color` as anstream reads it
#[test]
fn the_color_option_is_anstreams_choice() {
    for (mode, choice) in [
        (ColorMode::Auto, anstream::ColorChoice::Auto),
        (ColorMode::Always, anstream::ColorChoice::Always),
        (ColorMode::Never, anstream::ColorChoice::Never),
    ] {
        assert_eq!(mode.choice(), choice);
    }
}

/// A status is styled by its kind; to do and a status of no kind are plain
#[test]
fn statuses_are_styled_by_their_kind() {
    let styles: Vec<Style> = [
        Some(Kind::Active),
        Some(Kind::Review),
        Some(Kind::Blocked),
        Some(Kind::Done),
    ]
    .into_iter()
    .map(kind_style)
    .collect();
    for (i, style) in styles.iter().enumerate() {
        assert_ne!(*style, Style::new());
        assert!(!styles[..i].contains(style), "each kind its own");
    }
    assert_eq!(kind_style(Some(Kind::Skipped)), DIM);
    assert_eq!(kind_style(Some(Kind::Todo)), Style::new());
    assert_eq!(kind_style(None), Style::new());
}

/// A cell of owned text is a plain one; a text that fits its width isn't wrapped
#[test]
fn a_cell_of_a_string_is_plain_and_short_text_stays_whole() {
    let cell = Cell::from("x".to_owned());
    assert_eq!((cell.text.as_str(), cell.style), ("x", Style::new()));
    assert_eq!(wrap("one two", Some(20)), ["one two"]);
}
