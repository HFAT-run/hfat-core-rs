//! The shapes in which venues send a count, a time or a numeric id, and the shapes the helpers
//! refuse.

use hfat_core::lenient::{
    option_whole_number_from_str_or_number, option_whole_number_from_str_or_number_or_empty,
    whole_number_from_str_or_number,
};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Unsigned {
    #[serde(deserialize_with = "whole_number_from_str_or_number")]
    value: u64,
}

#[derive(Debug, Deserialize)]
struct Signed {
    #[serde(deserialize_with = "whole_number_from_str_or_number")]
    value: i64,
}

#[derive(Debug, Deserialize)]
struct Optional {
    #[serde(default, deserialize_with = "option_whole_number_from_str_or_number")]
    value: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct OptionalOrEmpty {
    #[serde(
        default,
        deserialize_with = "option_whole_number_from_str_or_number_or_empty"
    )]
    value: Option<i64>,
}

fn optional_or_empty(json: &str) -> Result<Option<i64>, serde_json::Error> {
    serde_json::from_str::<OptionalOrEmpty>(json).map(|parsed| parsed.value)
}

fn unsigned(json: &str) -> Result<u64, serde_json::Error> {
    serde_json::from_str::<Unsigned>(json).map(|parsed| parsed.value)
}

fn signed(json: &str) -> Result<i64, serde_json::Error> {
    serde_json::from_str::<Signed>(json).map(|parsed| parsed.value)
}

fn optional(json: &str) -> Result<Option<i64>, serde_json::Error> {
    serde_json::from_str::<Optional>(json).map(|parsed| parsed.value)
}

#[test]
fn a_quoted_and_a_bare_whole_number_read_as_the_same_value() {
    assert_eq!(
        unsigned(r#"{"value": "1793190102"}"#).unwrap(),
        1_793_190_102
    );
    assert_eq!(unsigned(r#"{"value": 1793190102}"#).unwrap(), 1_793_190_102);
    assert_eq!(
        unsigned(r#"{"value": "36028797018963971"}"#).unwrap(),
        36_028_797_018_963_971
    );
    assert_eq!(
        unsigned(r#"{"value": 36028797018963971}"#).unwrap(),
        36_028_797_018_963_971
    );
    assert_eq!(
        unsigned(r#"{"value": 18446744073709551615}"#).unwrap(),
        u64::MAX
    );
    assert_eq!(signed(r#"{"value": "-5"}"#).unwrap(), -5);
    assert_eq!(signed(r#"{"value": -5}"#).unwrap(), -5);
}

#[test]
fn a_number_handed_over_as_its_literal_reads_as_a_quoted_whole_number_does() {
    let literal =
        |text: &str| format!(r#"{{"value": {{"$serde_json::private::Number": "{text}"}}}}"#);

    assert_eq!(
        unsigned(&literal("36028797018963971")).unwrap(),
        36_028_797_018_963_971
    );
    assert_eq!(optional(&literal("-5")).unwrap(), Some(-5));
    assert!(unsigned(&literal("1.5")).is_err());
}

#[test]
fn a_value_that_is_not_a_whole_number_of_the_target_type_is_refused() {
    for json in [
        r#"{"value": 1.5}"#,
        r#"{"value": 1e3}"#,
        r#"{"value": 18446744073709551616}"#,
        r#"{"value": -1}"#,
        r#"{"value": "-1"}"#,
        r#"{"value": "1.5"}"#,
        r#"{"value": ""}"#,
        r#"{"value": "abc"}"#,
        r#"{"value": null}"#,
        r#"{"value": {"count": 5}}"#,
        "{}",
    ] {
        assert!(unsigned(json).is_err(), "{json}");
    }
    assert!(signed(r#"{"value": 9223372036854775808}"#).is_err());
    assert!(signed(r#"{"value": "9223372036854775808"}"#).is_err());
}

#[test]
fn an_optional_whole_number_is_none_only_when_the_venue_sent_null_or_nothing() {
    assert_eq!(optional("{}").unwrap(), None);
    assert_eq!(optional(r#"{"value": null}"#).unwrap(), None);
    assert_eq!(optional(r#"{"value": "7"}"#).unwrap(), Some(7));
    assert_eq!(optional(r#"{"value": 7}"#).unwrap(), Some(7));
    assert!(optional(r#"{"value": ""}"#).is_err());
    assert!(optional(r#"{"value": 1.5}"#).is_err());
}

#[test]
fn the_reader_for_empty_strings_reads_them_as_none_and_refuses_other_text() {
    for json in ["{}", r#"{"value": null}"#, r#"{"value": ""}"#] {
        assert_eq!(optional_or_empty(json).unwrap(), None, "{json}");
    }
    for json in [
        r#"{"value": "7"}"#,
        r#"{"value": 7}"#,
        r#"{"value": {"$serde_json::private::Number": "7"}}"#,
    ] {
        assert_eq!(optional_or_empty(json).unwrap(), Some(7), "{json}");
    }
    for json in [
        r#"{"value": " "}"#,
        r#"{"value": "abc"}"#,
        r#"{"value": 1.5}"#,
    ] {
        assert!(optional_or_empty(json).is_err(), "{json}");
    }
}
