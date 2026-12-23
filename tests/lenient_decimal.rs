//! The shapes in which venues send an amount, and the shapes the helpers refuse.

use std::str::FromStr;

use hfat_core::lenient::{decimal_from_str_or_number, option_decimal_from_str_or_number};
use rust_decimal::Decimal;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Required {
    #[serde(deserialize_with = "decimal_from_str_or_number")]
    amount: Decimal,
}

#[derive(Debug, Deserialize)]
struct Optional {
    #[serde(default, deserialize_with = "option_decimal_from_str_or_number")]
    amount: Option<Decimal>,
}

fn required(json: &str) -> Result<Decimal, serde_json::Error> {
    serde_json::from_str::<Required>(json).map(|parsed| parsed.amount)
}

fn optional(json: &str) -> Result<Option<Decimal>, serde_json::Error> {
    serde_json::from_str::<Optional>(json).map(|parsed| parsed.amount)
}

fn decimal(text: &str) -> Decimal {
    Decimal::from_str(text).unwrap()
}

#[test]
fn a_quoted_and_a_bare_amount_read_as_the_same_value() {
    assert_eq!(
        required(r#"{"amount": "0.00123400"}"#).unwrap(),
        decimal("0.001234")
    );
    assert_eq!(
        required(r#"{"amount": 0.001234}"#).unwrap(),
        decimal("0.001234")
    );
    assert_eq!(required(r#"{"amount": -7}"#).unwrap(), decimal("-7"));
    assert_eq!(
        required(r#"{"amount": 18446744073709551615}"#).unwrap(),
        Decimal::from(u64::MAX)
    );
}

#[test]
fn an_amount_in_exponent_form_is_read_exactly() {
    assert_eq!(
        required(r#"{"amount": "3.825e-9"}"#).unwrap(),
        decimal("0.000000003825")
    );
    assert_eq!(
        required(r#"{"amount": 3.825e-9}"#).unwrap(),
        decimal("0.000000003825")
    );
}

const LONG_LITERAL: &str = "0.1234567890123456789";

fn parser_keeps_text() -> bool {
    serde_json::from_str::<serde_json::Number>(LONG_LITERAL)
        .unwrap()
        .to_string()
        == LONG_LITERAL
}

#[test]
fn a_literal_with_more_digits_than_an_f64_holds_is_exact_when_the_parser_keeps_its_text() {
    if parser_keeps_text() {
        let json = format!(r#"{{"amount": {LONG_LITERAL}}}"#);
        assert_eq!(required(&json).unwrap(), decimal(LONG_LITERAL));
        assert_eq!(optional(&json).unwrap(), Some(decimal(LONG_LITERAL)));
    }
}

#[test]
fn a_number_without_quotes_is_rounded_to_28_decimal_places() {
    for (literal, expected) in [
        ("-1.4210854715202004e-14", "-0.0000000000000142108547152020"),
        ("2.5e-28", "0.0000000000000000000000000003"),
        ("-5e-29", "-0.0000000000000000000000000001"),
        ("-4e-29", "0.0000000000000000000000000000"),
    ] {
        let json = format!(r#"{{"amount": {literal}}}"#);
        let read = required(&json).unwrap();
        assert_eq!(read.to_string(), expected, "{literal}");
        assert_eq!(optional(&json).unwrap(), Some(read), "{literal}");
    }
}

#[test]
fn a_long_literal_without_quotes_is_rounded_only_past_the_28th_place() {
    if !parser_keeps_text() {
        return;
    }
    for (literal, expected) in [
        (
            "0.99999999999999999999999999999",
            "1.0000000000000000000000000000",
        ),
        (
            "8.00000000000000000000000000000001",
            "8.000000000000000000000000000",
        ),
    ] {
        let json = format!(r#"{{"amount": {literal}}}"#);
        assert_eq!(required(&json).unwrap().to_string(), expected, "{literal}");
    }
    let error = required(r#"{"amount": 8.00000000000000000000000000009}"#).unwrap_err();
    assert!(error.to_string().contains("ExactAmount"), "{error}");
}

#[test]
fn a_quoted_amount_that_no_decimal_holds_exactly_is_refused_and_never_rounded() {
    for text in [
        "12345678901234567890123456789012",
        "1234567890.12345678901234567891",
        "1e-30",
    ] {
        let json = format!(r#"{{"amount": "{text}"}}"#);
        let error = required(&json).unwrap_err();
        assert!(error.to_string().contains("ExactAmount"), "{error}");
        assert!(optional(&json).is_err(), "{text}");
    }
    let bare = r#"{"amount": 12345678901234567890123456789012}"#;
    assert!(required(bare).is_err());
    assert!(optional(bare).is_err());
}

fn normalized(mut coefficient: u128, mut power: i32) -> (u128, i32) {
    if coefficient == 0 {
        return (0, 0);
    }
    while coefficient.is_multiple_of(10) {
        coefficient /= 10;
        power += 1;
    }
    (coefficient, power)
}

fn a_decimal_holds((coefficient, power): (u128, i32)) -> bool {
    let integer = coefficient * 10_u128.pow(u32::try_from(power).unwrap_or(0));
    power >= -28 && integer < 1 << 96
}

#[test]
fn an_amount_near_the_limits_of_a_decimal_is_read_exactly_or_refused() {
    for count in 27..=30 {
        let digit_texts = [
            "9".repeat(count),
            "123456789012345678901234567895"[30 - count..].to_owned(),
            "792281625142643375935439503350"[..count].to_owned(),
            "792281625142643375935439503360"[..count].to_owned(),
            format!("{:0>count$}", 15),
            format!("{:0<count$}", 15),
            format!("00{}00", "7".repeat(count - 4)),
        ];
        for digits in &digit_texts {
            let coefficient: u128 = digits.parse().unwrap();
            for places in 0..=count {
                let (integer, fraction) = digits.split_at(count - places);
                for (exponent_text, exponent) in [("", 0), ("e0", 0), ("e-2", -2), ("E+2", 2)] {
                    let power = exponent - i32::try_from(places).unwrap();
                    let expected = normalized(coefficient, power);
                    for sign in ["", "-", "+"] {
                        let text = format!("{sign}{integer}.{fraction}{exponent_text}");
                        match required(&format!(r#"{{"amount": "{text}"}}"#)) {
                            Ok(read) => {
                                let scale = i32::try_from(read.scale()).unwrap();
                                let value = normalized(read.mantissa().unsigned_abs(), -scale);
                                assert_eq!(value, expected, "{text}");
                                let is_negative = sign == "-" && coefficient != 0;
                                assert_eq!(read.is_sign_negative(), is_negative, "{text}");
                            }
                            Err(error) => assert!(
                                !exponent_text.is_empty() || !a_decimal_holds(expected),
                                "{text}: {error}"
                            ),
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn an_object_where_an_amount_belongs_is_refused() {
    let error = required(r#"{"amount": {"price": "5"}}"#).unwrap_err();
    assert!(
        error.to_string().starts_with("invalid type: map"),
        "{error}"
    );
    let error = optional(r#"{"amount": {"price": "5"}}"#).unwrap_err();
    assert!(
        error.to_string().starts_with("invalid type: map"),
        "{error}"
    );
}

#[test]
fn a_required_amount_is_never_filled_in() {
    assert!(required(r#"{"amount": ""}"#).is_err());
    assert!(required(r#"{"amount": null}"#).is_err());
    assert!(required(r#"{"amount": "abc"}"#).is_err());
    assert!(required("{}").is_err());
}

#[test]
fn an_optional_amount_that_the_venue_left_out_reads_as_none() {
    assert_eq!(optional("{}").unwrap(), None);
    assert_eq!(optional(r#"{"amount": null}"#).unwrap(), None);
    assert_eq!(optional(r#"{"amount": ""}"#).unwrap(), None);
}

#[test]
fn an_optional_amount_that_the_venue_sent_reads_as_some() {
    assert_eq!(optional(r#"{"amount": "0"}"#).unwrap(), Some(Decimal::ZERO));
    assert_eq!(
        optional(r#"{"amount": 2}"#).unwrap(),
        Some(Decimal::from(2))
    );
    assert_eq!(
        optional(r#"{"amount": 1.5}"#).unwrap(),
        Some(decimal("1.5"))
    );
    assert!(optional(r#"{"amount": "abc"}"#).is_err());
}
