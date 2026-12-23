use super::*;

fn v(text: &str) -> ApiVersion {
    text.parse().unwrap()
}

#[test]
fn a_server_fits_with_the_same_major_and_at_least_the_minor() {
    let cases = [
        ("1.2", "1.2", ApiFit::Compatible),
        ("1.2", "1.3", ApiFit::Compatible),
        ("1.2", "1.1", ApiFit::ServerOlder),
        ("2.0", "1.9", ApiFit::ServerOlder),
        ("1.9", "2.0", ApiFit::ServerNewer),
        ("1.0", "3.5", ApiFit::ServerNewer),
    ];
    for (client, server, fit) in cases {
        assert_eq!(v(client).fit(v(server)), fit, "{client} on {server}");
    }
}

#[test]
fn it_is_written_and_read_as_major_dot_minor() {
    assert_eq!(v("12.04"), ApiVersion::new(12, 4));
    assert_eq!(ApiVersion::new(1, 0).to_string(), "1.0");
    assert_eq!(
        serde_json::to_value(API_VERSION).unwrap(),
        API_VERSION.to_string()
    );
    assert_eq!(
        serde_json::from_value::<ApiVersion>(serde_json::json!("3.1")).unwrap(),
        ApiVersion::new(3, 1)
    );
}

#[test]
fn anything_else_is_refused() {
    for text in [
        "",
        "1",
        "1.",
        ".1",
        "1.2.3",
        "a.b",
        "-1.0",
        "1.+2",
        " 1.0",
        "99999999999.0",
    ] {
        assert_eq!(
            text.parse::<ApiVersion>(),
            Err(MalformedApiVersion(text.into())),
            "{text:?}"
        );
    }
    assert!(serde_json::from_value::<ApiVersion>(serde_json::json!(1)).is_err());
    assert_eq!(
        MalformedApiVersion("x".into()).to_string(),
        "not an API version (MAJOR.MINOR): \"x\""
    );
}
