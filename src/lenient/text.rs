//! The reader of a value that a venue sends as a string in one place and as a number in another,
//! when the caller keeps it as text.

use std::fmt;

use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, Visitor};

use super::number_token::number_token;

/// Reads an `Option<String>` from a JSON string, a JSON number or `null`.
///
/// The field keeps the digits that the venue sent and no more. The reader states no type for the
/// value, so it does not parse it, round it or refuse it for being no whole number or no amount.
/// Use it for a key whose JSON type the venue does not state and whose meaning the caller does
/// not need as a number, such as an opaque id.
///
/// - A string gives its text unchanged. The empty string gives `Some("")`, because it is a value
///   that the venue sent.
/// - An integer of 64 bits gives its decimal text. `"42"` and `42` give the same text, and an id
///   above 2^53 keeps every digit.
/// - `null` gives `None`.
/// - A number with a fraction, or one beyond 64 bits, reaches this function as an `f64` in the
///   default build of `serde_json`, and the shortest text of that `f64` is not the text the venue
///   sent. It is an error and never a rounded text. With the `arbitrary_precision` feature of
///   `serde_json` on, such a number arrives as the text of its literal, and the field keeps that
///   text.
///
/// A key that is absent from the object does not call a `deserialize_with` function, so the field
/// also needs `#[serde(default)]`. That default is `None`, and it states that the venue sent
/// nothing.
///
/// # Errors
///
/// Fails on a boolean, an array and an object, and in the default build of `serde_json` on a
/// bare number with a fraction or beyond 64 bits.
///
/// # Examples
///
/// ```
/// use hfat_core::lenient::option_text_from_str_or_number;
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// struct Record {
///     #[serde(default, deserialize_with = "option_text_from_str_or_number")]
///     update_id: Option<String>,
/// }
///
/// let quoted: Record = serde_json::from_str(r#"{"update_id": "9007199254740993"}"#).unwrap();
/// let bare: Record = serde_json::from_str(r#"{"update_id": 9007199254740993}"#).unwrap();
/// let absent: Record = serde_json::from_str("{}").unwrap();
/// assert_eq!(quoted.update_id.as_deref(), Some("9007199254740993"));
/// assert_eq!(bare.update_id, quoted.update_id);
/// assert_eq!(absent.update_id, None);
/// ```
pub fn option_text_from_str_or_number<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    deserializer.deserialize_any(OptionTextVisitor)
}

const EXPECTING: &str = "text or a number, or null";

struct OptionTextVisitor;

impl<'de> Visitor<'de> for OptionTextVisitor {
    type Value = Option<String>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(EXPECTING)
    }

    fn visit_unit<E: de::Error>(self) -> Result<Option<String>, E> {
        Ok(None)
    }

    fn visit_none<E: de::Error>(self) -> Result<Option<String>, E> {
        Ok(None)
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Option<String>, E> {
        Ok(Some(text.to_owned()))
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Option<String>, E> {
        Ok(Some(value.to_string()))
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Option<String>, E> {
        Ok(Some(value.to_string()))
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Option<String>, E> {
        Err(E::custom(format_args!(
            "the number {value} reached the reader as an f64, so its text is not the one the \
             venue sent. The arbitrary_precision feature of serde_json keeps the text of such a \
             number"
        )))
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Option<String>, A::Error> {
        number_token(map, NumberLiteral, &self).map(Some)
    }
}

struct NumberLiteral;

impl<'de> DeserializeSeed<'de> for NumberLiteral {
    type Value = String;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<String, D::Error> {
        deserializer.deserialize_str(self)
    }
}

impl Visitor<'_> for NumberLiteral {
    type Value = String;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(EXPECTING)
    }

    fn visit_str<E: de::Error>(self, literal: &str) -> Result<String, E> {
        Ok(literal.to_owned())
    }
}
