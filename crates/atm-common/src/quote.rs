//! How atm's messages quote a value they name (an ID, a name, a stored value): in quotes, with what a terminal would
//! act on or hide escaped, so a message shows exactly what is there and a value can't rewrite the line around it.

use std::fmt::Write;

use serde_json::Value;

/// `text` quoted: in single quotes, or double quotes when it has a single quote and no double one; a backslash, that
/// quote, and the characters that don't print (control characters, separators other than the space, invisible format
/// characters) escaped by their code (a newline as `\n`, the bell as `\x07`).
#[must_use]
pub fn quoted(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(text.len() + 2);
    out.push(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if !printable(c) => {
                let code = u32::from(c);
                // Writing to a String can't fail. Every character that doesn't print is below U+10000 (controls,
                // separators, the format characters): four digits hold it
                let _ = if code < 0x100 {
                    write!(out, "\\x{code:02x}")
                } else {
                    write!(out, "\\u{code:04x}")
                };
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// A stored value quoted: a text as [`quoted`] quotes it, anything else as its JSON (`5`, `null`, `{"number":"x"}`).
#[must_use]
pub fn quoted_value(value: &Value) -> String {
    match value {
        Value::String(text) => quoted(text),
        other => other.to_string(),
    }
}

/// The invisible format characters text can carry (I30, ATM-679): the soft hyphen, zero-width spaces and joiners, the
/// left-to-right and right-to-left marks, the bidirectional embeddings, overrides and isolates (which can make a line
/// read in another order than it runs), the word joiner and invisible operators, and the byte-order mark. The one list
/// for what atm quotes escaped and what it never prints.
#[must_use]
pub fn invisible_format(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{feff}'
    )
}

/// Whether `c` prints as itself: not a control or invisible format character, nor a separator other than the space.
fn printable(c: char) -> bool {
    c == ' ' || !(c.is_control() || c.is_whitespace() || invisible_format(c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_text_is_quoted_with_what_doesnt_print_escaped() {
        for (text, shown) in [
            ("a b", "'a b'"),
            ("it's", "\"it's\""),
            ("it's \"x\"", "'it\\'s \"x\"'"),
            ("a\nb\\c\u{7}", "'a\\nb\\\\c\\x07'"),
            ("é\u{a0}\u{2028}", "'é\\xa0\\u2028'"),
            ("", "''"),
            // Invisible format characters are escaped: the isolates too (ATM-679)
            (
                "a\u{202e}b\u{2066}c\u{2069}\u{feff}",
                "'a\\u202eb\\u2066c\\u2069\\ufeff'",
            ),
        ] {
            assert_eq!(quoted(text), shown, "{text:?}");
        }
    }

    #[test]
    fn a_stored_value_is_quoted_when_a_text_and_its_json_otherwise() {
        for (value, shown) in [
            (json!("soon"), "'soon'"),
            (json!(5), "5"),
            (json!(0.5), "0.5"),
            (json!(null), "null"),
            (json!(true), "true"),
            (json!({"number": "x"}), r#"{"number":"x"}"#),
        ] {
            assert_eq!(quoted_value(&value), shown, "{value}");
        }
    }
}
