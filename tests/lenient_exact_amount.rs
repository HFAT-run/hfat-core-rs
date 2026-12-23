//! The shapes in which venues send an amount that a `Decimal` may not hold, and what
//! `ExactAmount` keeps of each.

use std::str::FromStr;

use hfat_core::lenient::{
    ExactAmount, exact_amount_from_str_or_number, option_exact_amount_from_str_or_number,
};
use rust_decimal::Decimal;
use serde::Deserialize;

const THIRTY_TWO_INTEGER_DIGITS: &str = "12345678901234567890123456789012";

#[derive(Debug, Deserialize)]
struct Required {
    #[serde(deserialize_with = "exact_amount_from_str_or_number")]
    amount: ExactAmount,
}

#[derive(Debug, Deserialize)]
struct Optional {
    #[serde(default, deserialize_with = "option_exact_amount_from_str_or_number")]
    amount: Option<ExactAmount>,
}

fn required(json: &str) -> Result<ExactAmount, serde_json::Error> {
    serde_json::from_str::<Required>(json).map(|parsed| parsed.amount)
}

fn optional(json: &str) -> Result<Option<ExactAmount>, serde_json::Error> {
    serde_json::from_str::<Optional>(json).map(|parsed| parsed.amount)
}

fn quoted(text: &str) -> String {
    format!(r#"{{"amount": "{text}"}}"#)
}

fn decimal(text: &str) -> ExactAmount {
    ExactAmount::Decimal(Decimal::from_str(text).unwrap())
}

fn beyond(text: &str) -> ExactAmount {
    ExactAmount::BeyondDecimal(text.to_owned())
}

#[test]
fn an_amount_that_a_decimal_holds_reads_as_a_decimal() {
    assert_eq!(
        required(&quoted("0.00123400")).unwrap(),
        decimal("0.001234")
    );
    assert_eq!(
        required(&quoted("3.825e-9")).unwrap(),
        decimal("0.000000003825")
    );
    assert_eq!(
        required(&quoted("-79228162514264337593543950335")).unwrap(),
        ExactAmount::Decimal(Decimal::MIN)
    );
    assert_eq!(required(r#"{"amount": -7}"#).unwrap(), decimal("-7"));
    assert_eq!(required(r#"{"amount": 1.5}"#).unwrap(), decimal("1.5"));
}

#[test]
fn a_decimal_text_that_no_decimal_holds_is_kept_unchanged() {
    for text in [
        THIRTY_TWO_INTEGER_DIGITS,
        "-12345678901234567890123456789012",
        "79228162514264337593543950336",
        "1234567890.12345678901234567891",
        "0.00000000000000000000000000001",
        "1e-30",
    ] {
        assert_eq!(required(&quoted(text)).unwrap(), beyond(text), "{text}");
    }
}

#[test]
fn a_text_that_ends_in_zeros_past_the_28th_place_reads_as_a_decimal() {
    assert_eq!(
        required(&quoted("0.100000000000000000000000000000")).unwrap(),
        decimal("0.1")
    );
    assert_eq!(
        required(&quoted("1234567890.12345678901234567890")).unwrap(),
        decimal("1234567890.1234567890123456789")
    );
}

#[test]
fn a_text_that_is_not_a_decimal_is_refused() {
    for json in [
        r#"{"amount": "abc"}"#,
        r#"{"amount": "1.2.3"}"#,
        r#"{"amount": "e5"}"#,
        r#"{"amount": "1e"}"#,
        r#"{"amount": ""}"#,
        r#"{"amount": null}"#,
        r#"{"amount": {"price": "5"}}"#,
        "{}",
    ] {
        assert!(required(json).is_err(), "{json}");
    }
    assert!(optional(r#"{"amount": "abc"}"#).is_err());
}

#[test]
fn an_optional_amount_reads_none_only_when_the_venue_sent_nothing() {
    assert_eq!(optional("{}").unwrap(), None);
    assert_eq!(optional(r#"{"amount": null}"#).unwrap(), None);
    assert_eq!(optional(r#"{"amount": ""}"#).unwrap(), None);
    assert_eq!(
        optional(&quoted(THIRTY_TWO_INTEGER_DIGITS)).unwrap(),
        Some(beyond(THIRTY_TWO_INTEGER_DIGITS))
    );
    assert_eq!(optional(r#"{"amount": 2}"#).unwrap(), Some(decimal("2")));
}

#[test]
fn a_bare_number_that_no_decimal_holds_is_kept_only_when_the_parser_keeps_its_text() {
    let json = format!(r#"{{"amount": {THIRTY_TWO_INTEGER_DIGITS}}}"#);
    let parser_keeps_text = serde_json::from_str::<serde_json::Number>(THIRTY_TWO_INTEGER_DIGITS)
        .unwrap()
        .to_string()
        == THIRTY_TWO_INTEGER_DIGITS;
    if parser_keeps_text {
        assert_eq!(required(&json).unwrap(), beyond(THIRTY_TWO_INTEGER_DIGITS));
        assert_eq!(
            optional(&json).unwrap(),
            Some(beyond(THIRTY_TWO_INTEGER_DIGITS))
        );
    } else {
        let error = required(&json).unwrap_err();
        assert!(error.to_string().contains("arbitrary_precision"), "{error}");
        assert!(optional(&json).is_err());
    }
}

#[test]
fn the_accessors_give_the_decimal_where_one_holds_the_value_and_always_the_exact_text() {
    let small = decimal("250.50");
    let large = beyond(THIRTY_TWO_INTEGER_DIGITS);
    assert_eq!(small.decimal(), Some(Decimal::new(25050, 2)));
    assert_eq!(large.decimal(), None);
    assert_eq!(small.text(), "250.50");
    assert_eq!(large.text(), THIRTY_TWO_INTEGER_DIGITS);
    assert_eq!(small.to_string(), "250.50");
    assert_eq!(large.to_string(), THIRTY_TWO_INTEGER_DIGITS);
}
