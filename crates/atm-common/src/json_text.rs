//! JSON as atm writes it: its files, its `--json` output and its API's bodies.

use serde_json::Value;

/// JSON as atm writes it: two-space indent, `": "` between a key and its value, non-ASCII as it is, keys in their order.
///
/// # Panics
/// Never: what atm writes is JSON values (and the model's types over them), which always serialize.
#[must_use]
pub fn to_json<T: serde::Serialize + ?Sized>(value: &T) -> String {
    serde_json::to_string_pretty(value).expect("JSON values always serialize")
}

/// JSON on one line, compact, and the line's end: what a stream of objects (a watch's events) prints for each.
///
/// # Panics
/// Never, as [`to_json`].
#[must_use]
pub fn to_json_line<T: serde::Serialize + ?Sized>(value: &T) -> String {
    serde_json::to_string(value).expect("JSON values always serialize") + "\n"
}

/// A stored value as a line of text names it: a text as it is, anything else as its JSON (`7`, `null`, `["a"]`).
#[must_use]
pub fn as_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn json_is_indented_by_two_with_non_ascii_as_it_is() {
        assert_eq!(
            to_json(&json!({"a": [1, "é"], "b": {}, "c": []})),
            "{\n  \"a\": [\n    1,\n    \"é\"\n  ],\n  \"b\": {},\n  \"c\": []\n}"
        );
    }

    #[test]
    fn a_line_is_compact_and_ends_the_line() {
        assert_eq!(
            to_json_line(&json!({"a": [1, "é"], "b": {}})),
            "{\"a\":[1,\"é\"],\"b\":{}}\n"
        );
    }

    #[test]
    fn keys_keep_their_order() {
        let value: Value = serde_json::from_str(r#"{"z": 1, "a": 2}"#).unwrap();
        assert_eq!(to_json(&value), "{\n  \"z\": 1,\n  \"a\": 2\n}");
    }

    #[test]
    fn a_text_is_itself_and_anything_else_its_json() {
        for (value, text) in [
            (json!("a b"), "a b"),
            (json!(""), ""),
            (json!(7), "7"),
            (json!(2.5), "2.5"),
            (json!(null), "null"),
            (json!(true), "true"),
            (json!(["a", 1]), r#"["a",1]"#),
        ] {
            assert_eq!(as_text(&value), text, "{value}");
        }
    }
}
