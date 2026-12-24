//! A batch whose elements decode alone, and the `Debug` texts of the WebSocket types.

#![cfg(feature = "ws")]

use hfat_core::DecodeError;
use hfat_core::bytes::Bytes;
use hfat_core::http::{HeaderMap, StatusCode};
use hfat_core::ws::{Error, Message, Undecodable, batch_from_json};
use serde::Deserialize;

#[derive(Debug, PartialEq, Deserialize)]
struct Order {
    id: u64,
}

const ORDERS: &str = r#"[{"id":1}, {"id": "SECRET"},{"id":3}]"#;

#[test]
fn an_element_that_cannot_be_read_costs_no_other_element() {
    let json = format!(r#"{{"result":{ORDERS}}}"#);
    let message = Message::text(json.as_str());
    let text = std::str::from_utf8(message.as_bytes()).unwrap();
    let inside = &text[10..10 + ORDERS.len()];
    for array in [inside, ORDERS] {
        let batch = batch_from_json::<Order>(&message, array).unwrap();
        assert_eq!(batch.len(), 3);
        assert_eq!(batch[0].as_ref().unwrap(), &Order { id: 1 });
        assert_eq!(batch[1].as_ref().unwrap_err().raw, r#"{"id": "SECRET"}"#);
        assert_eq!(batch[2].as_ref().unwrap(), &Order { id: 3 });
        assert!(!format!("{batch:?}").contains("SECRET"), "{batch:?}");
    }
}

/// A login message holds the key, and a gateway can set a session cookie in its refusal.
#[test]
fn debug_prints_no_content_of_a_message_and_no_header_value() {
    let message = Message::text(r#"{"key":"SECRET"}"#);
    assert_eq!(format!("{message:?}"), "Text(<16 bytes>)");
    let undecodable = Undecodable::new(message, None, DecodeError::from("no channel"));
    assert!(!format!("{undecodable:?}").contains("SECRET"));

    let mut headers = HeaderMap::new();
    headers.insert("set-cookie", "SECRET".parse().unwrap());
    let refused = Error::HandshakeRefused {
        status: StatusCode::FORBIDDEN,
        headers: Box::new(headers),
        body: Bytes::from_static(b"SECRET"),
    };
    assert_eq!(
        format!("{refused:?}"),
        r#"HandshakeRefused { status: 403, headers: ["set-cookie"], body: <6 bytes> }"#
    );
}
