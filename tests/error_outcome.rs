//! What `Error::outcome` and `Error::hint` say, for every variant. A wrong answer here makes a
//! caller send an order twice or give up on an order that was filled.

use bytes::Bytes;
use hfat_core::{Error, Outcome, SignError, TransportError, VendorError};
use http::{HeaderMap, StatusCode};

#[derive(Debug, thiserror::Error)]
#[error("code {0}")]
struct TestApiError(i64);

impl VendorError for TestApiError {
    fn outcome(&self, _status: StatusCode) -> Outcome {
        match self.0 {
            1 => Outcome::Unknown,
            _ => Outcome::Rejected,
        }
    }

    fn hint(&self) -> Option<&str> {
        (self.0 == 2).then_some("Fix the clock.")
    }
}

type TestError = Error<TestApiError, ()>;

fn api(code: i64) -> TestError {
    Error::Api {
        status: StatusCode::BAD_REQUEST,
        error: TestApiError(code),
        rate_limits: Box::new(()),
    }
}

fn decode(status: StatusCode, acceptance_stated: bool) -> TestError {
    Error::Decode {
        status,
        acceptance_stated,
        body: Bytes::from_static(b"<html>"),
        source: "not json".into(),
    }
}

#[test]
fn nothing_is_sent_when_the_failure_comes_before_the_connection() {
    let limit: TestError = Error::Limit {
        field: "clientOrderId",
        limit: 36,
        actual: 40,
    };
    let unsupported: TestError = Error::Unsupported { what: "a feature" };
    let sign: TestError = SignError::new("no key").into();
    let connect: TestError = TransportError::connect("dns").into();

    assert_eq!(limit.outcome(), Outcome::NotSent);
    assert_eq!(unsupported.outcome(), Outcome::NotSent);
    assert_eq!(sign.outcome(), Outcome::NotSent);
    assert_eq!(connect.outcome(), Outcome::NotSent);
}

#[test]
fn an_unsupported_request_says_what_and_that_nothing_was_sent() {
    let error: TestError = Error::Unsupported {
        what: "the time unit `Microsecond`",
    };

    assert_eq!(
        error.to_string(),
        "the time unit `Microsecond` is not supported, so nothing was sent"
    );
}

#[test]
fn a_failure_after_the_send_leaves_the_fate_unknown() {
    let error: TestError = TransportError::after_send("read timed out").into();

    assert_eq!(error.outcome(), Outcome::Unknown);
}

#[test]
fn a_build_failure_inside_the_transport_becomes_a_sign_error() {
    let error: TestError = TransportError::from(SignError::new("no key")).into();

    assert!(
        matches!(error, Error::Sign(_)),
        "expected Sign, got {error:?}"
    );
}

#[test]
fn the_venue_error_decides_the_outcome_of_an_api_error() {
    assert_eq!(api(1).outcome(), Outcome::Unknown);
    assert_eq!(api(3).outcome(), Outcome::Rejected);
}

#[test]
fn a_body_the_venue_did_not_write_is_never_read_as_a_refusal() {
    for status in [StatusCode::FORBIDDEN, StatusCode::BAD_GATEWAY] {
        let error: TestError = Error::Http {
            status,
            headers: Box::new(HeaderMap::new()),
            body: Bytes::from_static(b"<html>blocked</html>"),
        };
        assert_eq!(error.outcome(), Outcome::Unknown, "status {status}");
    }
}

#[test]
fn an_unreadable_answer_takes_its_outcome_from_the_stated_acceptance_and_not_from_the_status() {
    assert_eq!(
        decode(StatusCode::OK, true).outcome(),
        Outcome::SucceededUnreadable
    );
    assert_eq!(decode(StatusCode::OK, false).outcome(), Outcome::Unknown);
}

#[test]
fn the_venue_hint_is_part_of_the_message() {
    let error = api(2);

    assert_eq!(error.hint(), Some("Fix the clock."));
    assert_eq!(
        error.to_string(),
        "the venue answered HTTP 400 Bad Request with an error: code 2. Hint: Fix the clock."
    );
}

#[test]
fn an_unknown_outcome_without_a_venue_hint_still_says_to_check_before_resending() {
    let hint = api(1).hint().unwrap().to_owned();

    assert!(hint.contains("Check its state on the venue before you send it again"));
}

#[test]
fn a_refusal_without_a_venue_hint_has_no_hint() {
    let error = api(3);

    assert_eq!(error.hint(), None);
    assert!(!error.to_string().contains("Hint"));
}
