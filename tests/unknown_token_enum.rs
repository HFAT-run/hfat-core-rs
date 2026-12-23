//! An enum declared with `unknown_token_enum!` keeps a token it does not know, and writes back
//! exactly what it read, except a second spelling of a variant, which it writes in the first.
//! The macro is expanded here, in a crate that is not `hfat-core`, as a venue crate expands it.

use hfat_core::lenient::option_token_from_str_or_empty;
use serde::Deserialize;

hfat_core::unknown_token_enum! {
    /// The status of an order.
    enum OrderStatus {
        /// The order rests on the book.
        New = "NEW",
        /// The order was fully executed.
        PartiallyFilled = "PARTIALLY_FILLED",
        /// The order was cancelled. The venue of this test writes it in two ways.
        Canceled = "CANCELED" | "canceled",
    }
}

#[derive(Debug, Deserialize)]
struct Order {
    status: OrderStatus,
}

#[test]
fn a_documented_token_reads_as_its_variant() {
    let order: Order = serde_json::from_str(r#"{"status": "PARTIALLY_FILLED"}"#).unwrap();

    assert_eq!(order.status, OrderStatus::PartiallyFilled);
}

#[test]
fn a_token_the_venue_added_does_not_fail_the_response_and_is_kept() {
    let order: Order = serde_json::from_str(r#"{"status": "EXPIRED_IN_MATCH"}"#).unwrap();

    assert_eq!(
        order.status,
        OrderStatus::Unknown("EXPIRED_IN_MATCH".to_owned())
    );
    assert_eq!(order.status.as_str(), "EXPIRED_IN_MATCH");
}

#[test]
fn a_second_spelling_reads_as_its_variant_and_is_written_in_the_first() {
    let order: Order = serde_json::from_str(r#"{"status": "canceled"}"#).unwrap();

    assert_eq!(order.status, OrderStatus::Canceled);
    assert_eq!(order.status.as_str(), "CANCELED");
    assert_eq!(
        serde_json::to_string(&order.status).unwrap(),
        r#""CANCELED""#
    );
}

#[test]
fn the_token_is_written_back_exactly_as_it_was_read() {
    for token in ["NEW", "EXPIRED_IN_MATCH", ""] {
        let status = OrderStatus::from(token);

        assert_eq!(
            serde_json::to_string(&status).unwrap(),
            format!("\"{token}\"")
        );
        assert_eq!(status.to_string(), token);
    }
}

#[derive(Debug, Deserialize)]
struct MaybeOrder {
    #[serde(default, deserialize_with = "option_token_from_str_or_empty")]
    status: Option<OrderStatus>,
}

#[test]
fn an_optional_token_is_none_for_an_empty_string_and_keeps_an_unknown_one() {
    let read = |json: &str| serde_json::from_str::<MaybeOrder>(json).map(|order| order.status);

    for json in ["{}", r#"{"status": null}"#, r#"{"status": ""}"#] {
        assert_eq!(read(json).unwrap(), None, "{json}");
    }
    assert_eq!(
        read(r#"{"status": "EXPIRED_IN_MATCH"}"#).unwrap(),
        Some(OrderStatus::Unknown("EXPIRED_IN_MATCH".to_owned()))
    );
    assert!(read(r#"{"status": 1}"#).is_err());
}
