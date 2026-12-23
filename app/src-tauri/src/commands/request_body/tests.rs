use serde::Deserialize;
use serde_json::{Value, json};

use super::*;

#[derive(Debug, PartialEq, Deserialize, specta::Type)]
#[serde(deny_unknown_fields)]
struct Sample {
    text: String,
    #[serde(default)]
    count: u32,
}

/// The arguments a command is called with, as Tauri reads them: `body` beside `after`, read in turn
#[derive(Debug, Deserialize)]
struct Arguments {
    body: RequestBody<Sample>,
    after: String,
}

fn read(arguments: Value) -> (Result<Sample, AppError>, String) {
    let read: Arguments = serde_json::from_value(arguments).expect("the arguments read");
    (read.body.request(), read.after)
}

/// The refusal's message: always `Invalid`, the command's own
fn refusal(body: &Value) -> String {
    let (request, after) = read(json!({"body": body, "after": "next"}));
    assert_eq!(after, "next", "the arguments after it still read");
    match request {
        Err(AppError::Invalid(why)) => why,
        other => panic!("{body}: not an Invalid refusal: {other:?}"),
    }
}

#[test]
fn an_object_that_fits_is_the_request() {
    let (request, _) = read(json!({"body": {"text": "hi", "count": 2}, "after": "x"}));
    assert_eq!(
        request,
        Ok(Sample {
            text: "hi".into(),
            count: 2
        })
    );
}

#[test]
fn a_field_left_out_takes_its_default() {
    let (request, _) = read(json!({"body": {"text": "hi"}, "after": "x"}));
    assert_eq!(request.expect("read").count, 0);
}

#[test]
fn an_object_that_doesnt_fit_is_the_commands_refusal() {
    for (body, names) in [
        (json!({"text": "hi", "extra": 1}), "unknown field `extra`"),
        (json!({"count": 1}), "missing field `text`"),
        (json!({"text": 5}), "invalid type: integer `5`"),
        (
            json!({"extra": 1, "text": "hi", "more": [1, 2]}),
            "unknown field `extra`",
        ),
    ] {
        let why = refusal(&body);
        assert!(why.contains("not this request"), "{body}: {why}");
        assert!(why.contains(names), "{body}: {why}");
    }
}

#[test]
fn anything_but_an_object_is_refused_as_no_request() {
    for body in [
        json!(null),
        json!(true),
        json!(-3),
        json!(7),
        json!(1.5),
        json!("text"),
        json!(["hi", 2]),
    ] {
        let why = refusal(&body);
        assert!(
            why.contains("not this request: the body is an object"),
            "{body}: {why}"
        );
    }
}

#[test]
fn its_typescript_type_is_the_requests() {
    let mut types = specta::Types::default();
    assert_eq!(
        <RequestBody<Sample> as specta::Type>::definition(&mut types),
        <Sample as specta::Type>::definition(&mut types)
    );
}
