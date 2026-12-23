//! JSON as atm writes it: its files, its `--json` output and its API's bodies.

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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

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
}
