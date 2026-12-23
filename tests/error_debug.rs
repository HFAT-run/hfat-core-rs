//! What `{:?}` and `{}` of an `Error` and `{:?}` of a `Response` print. A body can hold the API
//! key, the IP allowlist or a balance of the account, a header can hold a session cookie, and a
//! log line must not carry them.

use std::error::Error as _;

use bytes::Bytes;
use hfat_core::{Error, Outcome, Response, VendorError};
use http::header::SET_COOKIE;
use http::{HeaderMap, HeaderValue, StatusCode};

#[derive(Debug, thiserror::Error)]
#[error("code {0}")]
struct TestApiError(i64);

impl VendorError for TestApiError {
    fn outcome(&self, _status: StatusCode) -> Outcome {
        Outcome::Rejected
    }
}

type TestError = Error<TestApiError, ()>;

const ACCOUNT_ANSWER: &[u8] = br#"{"apiKey":"SECRETKEY123","ipList":["203.0.113.7"]}"#;

fn headers_with_a_cookie() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(SET_COOKIE, HeaderValue::from_static("session=SECRETCOOKIE"));
    headers
}

#[derive(Debug, serde::Deserialize)]
struct Balance {
    #[allow(
        dead_code,
        reason = "the test needs the decoding to fail on this field"
    )]
    free: u64,
}

/// A decode error of `serde_json` for `body` read as a [`Balance`], with the decoder's own
/// message.
fn balance_decode_error(body: &'static [u8]) -> (TestError, String) {
    let decoder_error = serde_json::from_slice::<Balance>(body).unwrap_err();
    let message = decoder_error.to_string();
    let error = Error::Decode {
        status: StatusCode::OK,
        acceptance_stated: true,
        body: Bytes::from_static(body),
        source: decoder_error.into(),
    };
    (error, message)
}

/// Every text that a logger can print of `error`: `Debug`, `Display`, and the `Display` and
/// `Debug` of each error in its chain of sources.
fn printed_texts(error: &TestError) -> Vec<String> {
    let mut texts = vec![format!("{error:?}"), error.to_string()];
    let mut source = error.source();
    while let Some(next) = source {
        texts.push(next.to_string());
        texts.push(format!("{next:?}"));
        source = next.source();
    }
    texts
}

#[test]
fn a_decode_error_says_what_kind_and_where_and_prints_no_value_of_the_body() {
    let (wrong_type, wrong_type_message) =
        balance_decode_error(br#"{"apiKey":"SECRET-KEY-7","free":"SECRET-0.25"}"#);
    let (not_json, _) = balance_decode_error(b"<html>SECRET-PAGE</html>");

    assert!(
        wrong_type_message.contains("SECRET-0.25"),
        "{wrong_type_message}"
    );
    for error in [&wrong_type, &not_json] {
        for text in printed_texts(error) {
            assert!(!text.contains("SECRET"), "{text}");
        }
    }
    assert!(
        wrong_type.to_string().starts_with(
            "the HTTP 200 OK answer could not be decoded: \
             the JSON does not fit the answer type at line 1, column 45."
        ),
        "{wrong_type}"
    );
    assert!(
        not_json.to_string().starts_with(
            "the HTTP 200 OK answer could not be decoded: \
             the body is not valid JSON at line 1, column 1."
        ),
        "{not_json}"
    );
    assert!(
        format!("{wrong_type:?}").contains(&format!(
            "body: <{} bytes>",
            br#"{"apiKey":"SECRET-KEY-7","free":"SECRET-0.25"}"#.len()
        )),
        "{wrong_type:?}"
    );
    let Error::Decode { source, .. } = &wrong_type else {
        unreachable!()
    };
    assert_eq!(
        source.decoder_error().unwrap().to_string(),
        wrong_type_message
    );
}

#[test]
fn the_debug_text_of_an_http_error_holds_header_names_and_the_length_of_the_body() {
    let error: TestError = Error::Http {
        status: StatusCode::FORBIDDEN,
        headers: Box::new(headers_with_a_cookie()),
        body: Bytes::from_static(ACCOUNT_ANSWER),
    };

    let text = format!("{error:?}");

    assert!(!text.contains("SECRETKEY123"), "{text}");
    assert!(
        text.contains(&format!("body: <{} bytes>", ACCOUNT_ANSWER.len())),
        "{text}"
    );
    assert!(text.contains("status: 403"), "{text}");
    assert!(text.contains(r#"headers: ["set-cookie"]"#), "{text}");
    assert!(!text.contains("SECRETCOOKIE"), "{text}");
}

#[test]
fn the_debug_text_of_a_response_holds_header_names_and_no_header_value() {
    let response = Response::new(1_u8, 2_u8, StatusCode::OK, headers_with_a_cookie());

    assert_eq!(
        format!("{response:?}"),
        r#"Response { data: 1, rate_limits: 2, status: 200, headers: ["set-cookie"] }"#
    );
}

#[test]
fn the_variants_without_a_body_print_all_their_fields() {
    let api: TestError = Error::Api {
        status: StatusCode::BAD_REQUEST,
        error: TestApiError(7),
        rate_limits: Box::new(()),
    };
    let limit: TestError = Error::Limit {
        field: "clientOrderId",
        limit: 36,
        actual: 40,
    };

    assert_eq!(
        format!("{api:?}"),
        "Api { status: 400, error: TestApiError(7), rate_limits: () }"
    );
    assert_eq!(
        format!("{limit:?}"),
        r#"Limit { field: "clientOrderId", limit: 36, actual: 40 }"#
    );
}
