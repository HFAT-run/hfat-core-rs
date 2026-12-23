//! The readers of an optional boolean for which a venue writes an empty string.

use std::fmt;

use serde::de::{self, Deserializer, Unexpected, Visitor};

/// Reads an `Option<bool>` from a JSON boolean or `null`, with an empty string read as `None`.
///
/// It is for a venue that writes `""` where a field has no value. Without it such a field fails
/// the whole answer. `null` and the empty string give `None`. Every other string is an error,
/// `"true"` and `"false"` included. A key that is absent from the object does not call a
/// `deserialize_with` function, so the field also needs `#[serde(default)]`. That default is
/// `None`, and it states that the venue sent nothing.
///
/// # Errors
///
/// Fails on a value that is not a boolean, `null` or an empty string.
///
/// # Examples
///
/// ```
/// use hfat_core::lenient::option_bool_or_empty;
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// struct Account {
///     #[serde(default, deserialize_with = "option_bool_or_empty")]
///     borrowing: Option<bool>,
/// }
///
/// let empty: Account = serde_json::from_str(r#"{"borrowing": ""}"#).unwrap();
/// let set: Account = serde_json::from_str(r#"{"borrowing": true}"#).unwrap();
/// assert_eq!(empty.borrowing, None);
/// assert_eq!(set.borrowing, Some(true));
/// ```
pub fn option_bool_or_empty<'de, D>(deserializer: D) -> Result<Option<bool>, D::Error>
where
    D: Deserializer<'de>,
{
    deserializer.deserialize_any(OptionBoolVisitor)
}

struct OptionBoolVisitor;

impl Visitor<'_> for OptionBoolVisitor {
    type Value = Option<bool>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a boolean, an empty string or null")
    }

    fn visit_unit<E: de::Error>(self) -> Result<Option<bool>, E> {
        Ok(None)
    }

    fn visit_none<E: de::Error>(self) -> Result<Option<bool>, E> {
        Ok(None)
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Option<bool>, E> {
        Ok(Some(value))
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Option<bool>, E> {
        if text.is_empty() {
            Ok(None)
        } else {
            Err(E::invalid_value(Unexpected::Str(text), &self))
        }
    }
}

/// Reads an `Option<bool>` from the text `true` or `false`, a JSON boolean or `null`, with an empty
/// string read as `None`.
///
/// It is for a venue that writes a boolean as text. `null` and the empty string give `None`. Every
/// other string is an error, `TRUE`, `1` and `yes` included. A key that is absent from the object
/// does not call a `deserialize_with` function, so the field also needs `#[serde(default)]`.
///
/// # Errors
///
/// Fails on a value that is not a boolean, the text `true` or `false`, `null` or an empty string.
///
/// # Examples
///
/// ```
/// use hfat_core::lenient::option_bool_from_str_or_bool_or_empty;
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// struct Order {
///     #[serde(default, deserialize_with = "option_bool_from_str_or_bool_or_empty")]
///     reduce_only: Option<bool>,
/// }
///
/// let text: Order = serde_json::from_str(r#"{"reduce_only": "false"}"#).unwrap();
/// let empty: Order = serde_json::from_str(r#"{"reduce_only": ""}"#).unwrap();
/// assert_eq!(text.reduce_only, Some(false));
/// assert_eq!(empty.reduce_only, None);
/// ```
pub fn option_bool_from_str_or_bool_or_empty<'de, D>(
    deserializer: D,
) -> Result<Option<bool>, D::Error>
where
    D: Deserializer<'de>,
{
    deserializer.deserialize_any(OptionBoolTextVisitor)
}

struct OptionBoolTextVisitor;

impl Visitor<'_> for OptionBoolTextVisitor {
    type Value = Option<bool>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a boolean, the text true or false, an empty string or null")
    }

    fn visit_unit<E: de::Error>(self) -> Result<Option<bool>, E> {
        Ok(None)
    }

    fn visit_none<E: de::Error>(self) -> Result<Option<bool>, E> {
        Ok(None)
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Option<bool>, E> {
        Ok(Some(value))
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Option<bool>, E> {
        match text {
            "" => Ok(None),
            "true" => Ok(Some(true)),
            "false" => Ok(Some(false)),
            _ => Err(E::invalid_value(Unexpected::Str(text), &self)),
        }
    }
}
