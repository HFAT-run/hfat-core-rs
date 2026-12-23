//! The shapes in which a venue sends a key that the caller keeps as text, and the one shape the
//! helper refuses.

use hfat_core::lenient::option_text_from_str_or_number;
use serde::Deserialize;
use serde::de::IntoDeserializer;
use serde::de::value::{Error as ValueError, F64Deserializer};

#[derive(Debug, Deserialize)]
struct Optional {
    #[serde(default, deserialize_with = "option_text_from_str_or_number")]
    value: Option<String>,
}

fn optional(json: &str) -> Result<Option<String>, serde_json::Error> {
    serde_json::from_str::<Optional>(json).map(|parsed| parsed.value)
}

#[test]
fn a_quoted_and_a_bare_integer_read_as_the_same_text() {
    for text in ["1813", "-5", "9007199254740993"] {
        let from_text = optional(&format!(r#"{{"value": "{text}"}}"#)).unwrap();
        let from_number = optional(&format!(r#"{{"value": {text}}}"#)).unwrap();
        assert_eq!(from_text.as_deref(), Some(text));
        assert_eq!(from_number.as_deref(), Some(text));
    }
}

#[test]
fn a_string_is_kept_as_sent_and_only_null_or_a_missing_key_is_none() {
    assert_eq!(optional("{}").unwrap(), None);
    assert_eq!(optional(r#"{"value": null}"#).unwrap(), None);
    for text in ["", "007", "abc-1.50"] {
        let parsed = optional(&format!(r#"{{"value": "{text}"}}"#)).unwrap();
        assert_eq!(parsed.as_deref(), Some(text));
    }
}

#[test]
fn a_number_handed_over_as_its_literal_keeps_the_text_of_the_literal() {
    for text in ["36028797018963971", "1.50", "18446744073709551616"] {
        let json = format!(r#"{{"value": {{"$serde_json::private::Number": "{text}"}}}}"#);
        assert_eq!(optional(&json).unwrap().as_deref(), Some(text));
    }
}

#[test]
fn a_number_that_reached_the_helper_as_an_f64_is_refused_and_never_rounded() {
    let deserializer: F64Deserializer<ValueError> = 1.5_f64.into_deserializer();
    assert!(option_text_from_str_or_number(deserializer).is_err());
}
