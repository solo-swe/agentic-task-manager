use super::*;

fn read(json: &str) -> InputValue {
    serde_json::from_str(json).expect("JSON")
}

/// Each JSON value is read as given, and shown as a refusal shows it: a text quoted, anything else as its JSON
#[test]
fn each_value_is_read_and_shown_as_given() {
    for (json, value, shown) in [
        ("null", InputValue::Null, "null"),
        ("\"a.rs\"", InputValue::Text("a.rs".into()), "'a.rs'"),
        ("5", InputValue::Other("5".into()), "5"),
        ("-2", InputValue::Other("-2".into()), "-2"),
        ("1.5", InputValue::Other("1.5".into()), "1.5"),
        ("true", InputValue::Other("true".into()), "true"),
        ("[]", InputValue::List(Vec::new()), "[]"),
        (
            r#"["UC-1",null,[2]]"#,
            InputValue::List(vec![
                InputValue::Text("UC-1".into()),
                InputValue::Null,
                InputValue::List(vec![InputValue::Other("2".into())]),
            ]),
            r#"["UC-1",null,[2]]"#,
        ),
        (
            r#"{"a": 1, "b\"": ["x"]}"#,
            InputValue::Other(r#"{"a":1,"b\"":["x"]}"#.into()),
            r#"{"a":1,"b\"":["x"]}"#,
        ),
    ] {
        assert_eq!(read(json), value, "{json}");
        assert_eq!(value.shown(), shown, "{json}");
    }
}

/// A text's JSON is escaped; shown, it is quoted as atm quotes what it was given
#[test]
fn a_text_is_escaped_in_json_and_quoted_when_shown() {
    let text = InputValue::Text("a\"b".into());
    assert_eq!(text.json(), r#""a\"b""#);
    assert_eq!(text.shown(), quoted("a\"b"));
}
