use corridor::{Endpoint, Protocol};
use serde_json::json;

use super::*;

fn header(name: &str, value: &str) -> HttpHeader {
    HttpHeader::new(name, value).unwrap()
}

fn get(path: &str) -> Call {
    Call::Http {
        method: HttpMethod::Get,
        path: RequestPath::new(path).unwrap(),
        headers: HttpHeaders::new(vec![header("If-None-Match", "\"e1\"")]).unwrap(),
        body: HttpBody::default(),
    }
}

#[test]
fn the_protocol_is_atm_on_its_socket() {
    assert_eq!(AtmProtocol::NAME, "atm");
    assert_eq!(
        AtmProtocol::ENDPOINT,
        Endpoint::unix("~/.local/share/atm/corridor.sock")
    );
    const {
        assert!(
            AtmProtocol::COMPATIBLE <= AtmProtocol::VERSION,
            "corridor refuses COMPATIBLE above VERSION"
        );
    };
}

#[test]
fn the_name_and_the_socket_are_in_corridors_patterns() {
    let name = AtmProtocol::NAME.as_bytes();
    assert!(name.len() <= 64 && (name[0].is_ascii_lowercase() || name[0].is_ascii_digit()));
    assert!(
        name.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b".-".contains(c))
    );

    let rest = SOCKET
        .strip_prefix("~/")
        .expect("under the SSH user's home");
    assert!(SOCKET.len() <= 255);
    for part in rest.split('/') {
        assert!(!part.is_empty() && part != "." && part != "..", "{part:?}");
        assert!(
            part.chars()
                .all(|c| c.is_ascii_alphanumeric() || "._- ".contains(c)),
            "{part:?}"
        );
    }
}

#[test]
fn a_call_and_a_reply_round_trip_as_json() {
    let call = Call::Http {
        method: HttpMethod::Post,
        path: RequestPath::new(
            "api/v2/workspaces/default/projects/1f3a9c2e/reviews/CR-12/decision?x=1",
        )
        .unwrap(),
        headers: HttpHeaders::new(vec![header("Content-Type", "application/json")]).unwrap(),
        body: HttpBody::new(br#"{"decision":"approved"}"#.to_vec()).unwrap(),
    };
    let text = serde_json::to_value(&call).unwrap();
    assert_eq!(
        text,
        json!({"http": {
            "method": "POST",
            "path": "api/v2/workspaces/default/projects/1f3a9c2e/reviews/CR-12/decision?x=1",
            "headers": [["Content-Type", "application/json"]],
            "body": "eyJkZWNpc2lvbiI6ImFwcHJvdmVkIn0=",
        }})
    );
    assert_eq!(serde_json::from_value::<Call>(text).unwrap(), call);

    let reply = Reply::Http {
        status: HttpStatus::new(304).unwrap(),
        headers: HttpHeaders::new(vec![header("ETag", "\"e1\"")]).unwrap(),
        body: HttpBody::new(vec![0, 159, 255]).unwrap(),
    };
    let text = serde_json::to_string(&reply).unwrap();
    assert_eq!(serde_json::from_str::<Reply>(&text).unwrap(), reply);
}

#[test]
fn every_method_reads_back_as_written() {
    use HttpMethod::{Delete, Get, Head, Patch, Post, Put};
    for method in [Get, Head, Post, Put, Patch, Delete] {
        let text = serde_json::to_value(method).unwrap();
        assert_eq!(text, json!(method.as_str()));
        assert_eq!(serde_json::from_value::<HttpMethod>(text).unwrap(), method);
    }
    assert!(serde_json::from_value::<HttpMethod>(json!("OPTIONS")).is_err());
}

#[test]
fn paths_from_the_servers_root_only() {
    for path in [
        "",
        "api/v2/workspaces",
        "p/1f3a9c2e/docs/a%20b.md",
        "api/x?q=a/../b",
        "__atm/whoami",
    ] {
        let made = RequestPath::new(path).unwrap();
        assert_eq!((made.as_str(), made.to_string().as_str()), (path, path));
    }
    for path in [
        "/api", "\\api", "api/../x", "..", "a b", "a\tb", "a\nb", "a#b", "a\u{7f}",
    ] {
        assert_eq!(
            RequestPath::new(path),
            Err(ProtocolError::Path(path.to_owned())),
            "{path:?}"
        );
        assert!(
            serde_json::from_value::<RequestPath>(json!(path)).is_err(),
            "{path:?} read off the wire"
        );
    }
    let long = "a".repeat(MAX_PATH + 1);
    assert_eq!(
        RequestPath::new(long),
        Err(ProtocolError::PathTooLong(MAX_PATH + 1))
    );
    assert!(RequestPath::new("a".repeat(MAX_PATH)).is_ok());
}

#[test]
fn headers_are_tokens_with_single_line_values() {
    let made = header("X-Atm_1!", "a value: with \"quotes\" and ü");
    assert_eq!(
        (made.name(), made.value()),
        ("X-Atm_1!", "a value: with \"quotes\" and ü")
    );
    for name in ["", "Bad Name", "Bad:Name", "Bad\nName", "ü"] {
        assert_eq!(
            HttpHeader::new(name, "v"),
            Err(ProtocolError::HeaderName(name.to_owned())),
            "{name:?}"
        );
    }
    for value in ["a\r\nX-Injected: 1", "a\nb", "a\0b"] {
        assert_eq!(
            HttpHeader::new("X", value),
            Err(ProtocolError::HeaderValue("X".to_owned())),
            "{value:?}"
        );
    }
    assert!(serde_json::from_value::<HttpHeader>(json!(["X", "a\nb"])).is_err());
}

#[test]
fn headers_are_limited_in_number_and_size() {
    let many = |n| {
        (0..n)
            .map(|i| header(&format!("X-{i}"), "v"))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        HttpHeaders::new(many(MAX_HEADERS))
            .unwrap()
            .as_slice()
            .len(),
        MAX_HEADERS
    );
    assert!(matches!(
        HttpHeaders::new(many(MAX_HEADERS + 1)),
        Err(ProtocolError::TooManyHeaders { count: 101, .. })
    ));

    let at = header("X", &"v".repeat(MAX_HEADER_BYTES - 1));
    assert!(HttpHeaders::new(vec![at.clone()]).is_ok());
    let over = vec![at, header("Y", "")];
    assert_eq!(
        HttpHeaders::new(over.clone()),
        Err(ProtocolError::TooManyHeaders {
            count: 2,
            bytes: MAX_HEADER_BYTES + 1
        })
    );
    assert!(serde_json::from_value::<HttpHeaders>(serde_json::to_value(over).unwrap()).is_err());
}

#[test]
fn bodies_are_limited_and_must_be_base64() {
    assert_eq!(
        HttpBody::new(vec![7; MAX_BODY]).unwrap().into_bytes().len(),
        MAX_BODY
    );
    assert_eq!(
        HttpBody::new(vec![7; MAX_BODY + 1]),
        Err(ProtocolError::BodyTooLarge(MAX_BODY + 1))
    );

    let error = |text: String| {
        serde_json::from_value::<HttpBody>(json!(text))
            .unwrap_err()
            .to_string()
    };
    assert_eq!(error("not base64!".to_owned()), "the body isn't base64");
    assert_eq!((MAX_BODY + 5) % 3, 0);
    let over = BASE64.encode(vec![7; MAX_BODY + 5]);
    assert!(over.len() > MAX_BODY.div_ceil(3) * 4);
    assert_eq!(
        error(over),
        format!("the body is {} bytes, over {MAX_BODY}", MAX_BODY + 5)
    );
    assert_eq!(HttpBody::new(vec![1, 2]).unwrap().as_bytes(), [1, 2]);
    let just_over = BASE64.encode(vec![7; MAX_BODY + 1]);
    assert_eq!(just_over.len(), MAX_BODY.div_ceil(3) * 4);
    assert_eq!(
        error(just_over),
        format!("the body is {} bytes, over {MAX_BODY}", MAX_BODY + 1)
    );
}

#[test]
fn statuses_are_100_to_599() {
    for code in [100, 200, 304, 599] {
        assert_eq!(u16::from(HttpStatus::new(code).unwrap()), code);
        assert_eq!(HttpStatus::new(code).unwrap().code(), code);
    }
    for code in [0, 99, 600] {
        assert_eq!(HttpStatus::new(code), Err(ProtocolError::Status(code)));
        assert!(serde_json::from_value::<HttpStatus>(json!(code)).is_err());
    }
}

#[test]
fn the_largest_call_and_reply_fit_in_a_corridor_message() {
    let headers = (0..MAX_HEADERS)
        .map(|i| {
            header(
                &format!("X-{i:03}"),
                &"\"".repeat(MAX_HEADER_BYTES / MAX_HEADERS - 5),
            )
        })
        .collect();
    let headers = HttpHeaders::new(headers).unwrap();
    let body = HttpBody::new(vec![255; MAX_BODY]).unwrap();
    let call = Call::Http {
        method: HttpMethod::Delete,
        path: RequestPath::new("a".repeat(MAX_PATH)).unwrap(),
        headers: headers.clone(),
        body: body.clone(),
    };
    let reply = Reply::Http {
        status: HttpStatus::new(200).unwrap(),
        headers,
        body,
    };
    for size in [
        serde_json::to_vec(&call).unwrap().len(),
        serde_json::to_vec(&reply).unwrap().len(),
    ] {
        assert!(
            size < CORRIDOR_MESSAGE_LIMIT - 32 * 1024,
            "{size} bytes leaves too little of corridor's room"
        );
    }
    assert_eq!(get("api/v2/workspaces"), get("api/v2/workspaces"));
}

fn id(text: &str) -> RemoteId {
    RemoteId::new(text).unwrap()
}

#[test]
fn subscriptions_and_their_event_round_trip_as_json() {
    let cases = [
        (
            Subscription::Workspace {
                workspace: id("default"),
            },
            json!({"kind": "workspace", "workspace": "default"}),
        ),
        (
            Subscription::Project {
                workspace: id("default"),
                project: id("atm"),
            },
            json!({"kind": "project", "workspace": "default", "project": "atm"}),
        ),
        (
            Subscription::WorkingCopy {
                workspace: id("w_2"),
                project: id("my.project-1"),
            },
            json!({"kind": "working_copy", "workspace": "w_2", "project": "my.project-1"}),
        ),
    ];
    for (subscription, written) in cases {
        assert_eq!(serde_json::to_value(&subscription).unwrap(), written);
        assert_eq!(
            serde_json::from_value::<Subscription>(written).unwrap(),
            subscription
        );
    }
    assert_eq!(
        serde_json::to_value(Event::Changed).unwrap(),
        json!("changed")
    );
    assert_eq!(
        serde_json::from_value::<Event>(json!("changed")).unwrap(),
        Event::Changed
    );
}

#[test]
fn malformed_subscriptions_and_events_are_refused() {
    let refused = [
        json!("anything"),
        json!({"kind": "machine", "workspace": "default"}),
        json!({"kind": "workspace"}),
        json!({"kind": "project", "workspace": "default"}),
        json!({"kind": "workspace", "workspace": 7}),
        json!({"kind": "workspace", "workspace": "../etc"}),
        json!({"kind": "workspace", "workspace": "a b"}),
        json!({"kind": "project", "workspace": "default", "project": ""}),
    ];
    for written in refused {
        assert!(
            serde_json::from_value::<Subscription>(written.clone()).is_err(),
            "{written}"
        );
    }
    assert!(serde_json::from_value::<Event>(json!({"changed": 1})).is_err());
    assert!(serde_json::from_value::<Event>(json!("deleted")).is_err());
}

#[test]
fn ids_are_short_plain_tokens() {
    for good in [
        "a",
        "default",
        "My_Project.2",
        "x-y",
        "-x",
        ".x",
        &"a".repeat(MAX_ID),
    ] {
        assert_eq!(id(good).as_str(), good);
        assert_eq!(String::from(id(good)), good);
    }
    let too_long = "a".repeat(MAX_ID + 1);
    for bad in ["", "a b", "a/b", "a\\b", "é", "a\n", too_long.as_str()] {
        assert_eq!(
            RemoteId::new(bad),
            Err(ProtocolError::Id(bad.into())),
            "{bad:?}"
        );
    }
}

#[test]
fn errors_say_what_is_wrong() {
    assert_eq!(
        ProtocolError::Path("/x".into()).to_string(),
        "the path \"/x\" isn't one from the server's root: no leading slash, no spaces, control characters, `#` or `..` parts"
    );
    assert_eq!(
        ProtocolError::PathTooLong(9000).to_string(),
        "the path is 9000 bytes, over 8192"
    );
    assert_eq!(
        ProtocolError::HeaderName("a b".into()).to_string(),
        "the header name \"a b\" isn't a token"
    );
    assert_eq!(
        ProtocolError::HeaderValue("X".into()).to_string(),
        "the header \"X\"'s value has a line break or a NUL in it"
    );
    assert_eq!(
        ProtocolError::TooManyHeaders {
            count: 101,
            bytes: 5
        }
        .to_string(),
        "101 headers of 5 bytes, over 100 headers or 65536 bytes"
    );
    assert_eq!(
        ProtocolError::Status(600).to_string(),
        "600 isn't an HTTP status (100 to 599)"
    );
    assert_eq!(
        ProtocolError::Id("a b".into()).to_string(),
        "\"a b\" isn't a workspace or project ID: 1 to 128 letters, digits, `-`, `_` or `.`"
    );
    assert_eq!(
        ProtocolError::Gzip.to_string(),
        "the body isn't gzip, or unzips past 67108864 bytes"
    );
    assert_eq!(
        ProtocolError::Pieces(1).to_string(),
        format!("1 isn't a number of pieces (2 to {MAX_PIECES})")
    );
    assert_eq!(
        ProtocolError::PieceIndex(99).to_string(),
        format!("99 isn't a piece's index (under {MAX_PIECES})")
    );
    assert_eq!(
        ProtocolError::PiecedTooLarge(9).to_string(),
        "the reply is 9 bytes, over 67108864 even in pieces"
    );
}

fn headers(pairs: &[(&str, &str)]) -> HttpHeaders {
    HttpHeaders::new(pairs.iter().map(|(n, v)| header(n, v)).collect()).unwrap()
}

#[test]
fn a_call_asks_for_gzip_by_its_accept_encoding() {
    for (asked, gzip) in [
        (vec![], false),
        (vec![("Accept-Encoding", "gzip")], true),
        (vec![("accept-encoding", "br, GZIP;q=0.5")], true),
        (vec![("accept-encoding", "br, deflate")], false),
        (vec![("accept-encoding", "gzipped")], false),
        (vec![("x-accept-encoding", "gzip")], false),
    ] {
        assert_eq!(headers(&asked).asks_gzip(), gzip, "{asked:?}");
    }
}

#[test]
fn a_reply_says_its_coding_by_its_content_encoding() {
    assert!(headers(&[("Content-Encoding", " gzip ")]).says_gzip());
    assert!(!headers(&[("content-encoding", "br")]).says_gzip());
    assert!(headers(&[("content-encoding", "br")]).says_coding());
    assert!(!headers(&[("etag", "\"t\"")]).says_coding());
}

#[test]
fn gzip_round_trips_and_shrinks_repetitive_json() {
    let tasks = br#"{"id":"T-1","status":"todo"},"#.repeat(10_000);
    let zipped = gzip(&tasks).unwrap();
    assert!(
        zipped.len() * 10 < tasks.len(),
        "{} of {}",
        zipped.len(),
        tasks.len()
    );
    assert_eq!(gunzip(&zipped).unwrap(), tasks);
    assert_eq!(gunzip(&gzip(b"").unwrap()).unwrap(), b"");
}

#[test]
fn gunzip_refuses_what_isnt_gzip_and_what_unzips_past_its_limit() {
    assert_eq!(gunzip(b"not gzip"), Err(ProtocolError::Gzip));
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    let zeros = vec![0; 1024 * 1024];
    for _ in 0..=MAX_UNZIPPED / zeros.len() {
        std::io::Write::write_all(&mut encoder, &zeros).unwrap();
    }
    let bomb = encoder.finish().unwrap();
    assert!(bomb.len() < MAX_BODY);
    assert_eq!(gunzip(&bomb), Err(ProtocolError::Gzip));
    let exactly = gzip(&vec![0; MAX_UNZIPPED]).unwrap();
    assert_eq!(gunzip(&exactly).unwrap().len(), MAX_UNZIPPED);
}

#[test]
fn a_call_asks_for_pieces_by_its_header() {
    for (asked, pieces) in [
        (vec![], false),
        (vec![("atm-accept-pieces", "yes")], true),
        (vec![("ATM-Accept-Pieces", " YES ")], true),
        (vec![("atm-accept-pieces", "no")], false),
        (vec![("accept-pieces", "yes")], false),
    ] {
        assert_eq!(headers(&asked).asks_pieces(), pieces, "{asked:?}");
    }
}

#[test]
fn a_reply_is_cut_in_pieces_of_a_calls_body_in_order_up_to_its_limit() {
    let bytes: Vec<u8> = (0..MAX_BODY * 2 + 5)
        .map(|i| u8::try_from(i % 251).unwrap())
        .collect();
    let cut = pieces(&bytes).unwrap();
    assert_eq!(
        cut.iter().map(|p| p.as_bytes().len()).collect::<Vec<_>>(),
        [MAX_BODY, MAX_BODY, 5]
    );
    assert_eq!(cut.concat_bytes(), bytes);
    assert_eq!(
        pieces(&[1, 2]).unwrap(),
        [HttpBody::new(vec![1, 2]).unwrap()]
    );
    assert_eq!(pieces(b"").unwrap(), [HttpBody::default()]);
    assert_eq!(pieces(&vec![0; MAX_UNZIPPED]).unwrap().len(), MAX_PIECES);
    assert_eq!(
        pieces(&vec![0; MAX_UNZIPPED + 1]),
        Err(ProtocolError::PiecedTooLarge(MAX_UNZIPPED + 1))
    );
}

trait ConcatBytes {
    fn concat_bytes(&self) -> Vec<u8>;
}

impl ConcatBytes for Vec<HttpBody> {
    fn concat_bytes(&self) -> Vec<u8> {
        self.iter().flat_map(|p| p.as_bytes().to_vec()).collect()
    }
}

#[test]
fn a_count_is_2_to_the_most_pieces_and_an_index_under_it_on_the_wire_too() {
    assert_eq!(PieceCount::new(2).unwrap().get(), 2);
    assert_eq!(PieceCount::new(MAX_PIECES).unwrap().get(), MAX_PIECES);
    for count in [0, 1, MAX_PIECES + 1] {
        assert_eq!(PieceCount::new(count), Err(ProtocolError::Pieces(count)));
        assert!(serde_json::from_value::<PieceCount>(json!(count)).is_err());
    }
    let later: Vec<usize> = PieceCount::new(4)
        .unwrap()
        .later()
        .map(PieceIndex::get)
        .collect();
    assert_eq!(later, [1, 2, 3]);
    assert_eq!(PieceIndex::new(0).unwrap().get(), 0);
    assert_eq!(
        PieceIndex::new(MAX_PIECES),
        Err(ProtocolError::PieceIndex(MAX_PIECES))
    );
    assert!(serde_json::from_value::<PieceIndex>(json!(MAX_PIECES)).is_err());
}

#[test]
fn a_reply_in_pieces_and_a_pieces_call_round_trip_and_fit_in_a_message() {
    let reply = Reply::Pieces {
        status: HttpStatus::new(200).unwrap(),
        headers: headers(&[("content-encoding", "gzip")]),
        reply: ReplyKey::new(7),
        count: PieceCount::new(3).unwrap(),
        first: HttpBody::new(vec![255; MAX_BODY]).unwrap(),
    };
    let text = serde_json::to_vec(&reply).unwrap();
    assert!(text.len() < CORRIDOR_MESSAGE_LIMIT - 32 * 1024);
    assert_eq!(serde_json::from_slice::<Reply>(&text).unwrap(), reply);
    let call = Call::Piece {
        reply: ReplyKey::new(7),
        index: PieceIndex::new(2).unwrap(),
    };
    let text = serde_json::to_value(&call).unwrap();
    assert_eq!(text, json!({"piece": {"reply": 7, "index": 2}}));
    assert_eq!(serde_json::from_value::<Call>(text).unwrap(), call);
    let piece = Reply::Piece {
        body: HttpBody::new(vec![1]).unwrap(),
    };
    let text = serde_json::to_string(&piece).unwrap();
    assert_eq!(serde_json::from_str::<Reply>(&text).unwrap(), piece);
    assert_eq!(ReplyKey::new(7).get(), 7);
}
