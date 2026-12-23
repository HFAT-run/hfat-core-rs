//! [`ExactAmount`], an amount that a venue sent, kept exact also where a [`Decimal`] cannot hold
//! it, and its two readers.

use std::borrow::Cow;
use std::fmt;

use rust_decimal::Decimal;
use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, Visitor};

use super::decimal_text::{DecimalReading, read_decimal_text};
use super::number_token::number_token;

/// An amount as the venue sent it: a [`Decimal`] where a [`Decimal`] holds the value exactly, and
/// the venue's text otherwise.
///
/// A [`Decimal`] holds at most 28 decimal places and a magnitude up to `Decimal::MAX`, about
/// 7.9 × 10^28. Some venues send amounts beyond that, for example a withdrawal maximum with 32
/// integer digits. A field of this type keeps such a value as [`ExactAmount::BeyondDecimal`], so
/// the answer still decodes and no digit is lost. Read the field with
/// [`exact_amount_from_str_or_number`] or [`option_exact_amount_from_str_or_number`].
///
/// Two values are equal when they are the same variant with the same content. A
/// `BeyondDecimal` compares its text, so `"1e31"` and `"10000000000000000000000000000000"` are
/// not equal.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ExactAmount {
    /// The value, held exactly by a [`Decimal`].
    Decimal(Decimal),
    /// The venue's text, unchanged: a decimal literal whose value no [`Decimal`] holds, because
    /// its magnitude exceeds `Decimal::MAX` or it has a digit that a [`Decimal`] would round off.
    BeyondDecimal(String),
}

impl ExactAmount {
    /// The value as a [`Decimal`].
    ///
    /// - none: the value is [`ExactAmount::BeyondDecimal`], so no [`Decimal`] holds it.
    #[must_use]
    pub const fn decimal(&self) -> Option<Decimal> {
        match self {
            Self::Decimal(decimal) => Some(*decimal),
            Self::BeyondDecimal(_) => None,
        }
    }

    /// The exact value as decimal text: the text of the [`Decimal`], or the venue's text.
    #[must_use]
    pub fn text(&self) -> Cow<'_, str> {
        match self {
            Self::Decimal(decimal) => Cow::Owned(decimal.to_string()),
            Self::BeyondDecimal(text) => Cow::Borrowed(text),
        }
    }
}

impl fmt::Display for ExactAmount {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Decimal(decimal) => fmt::Display::fmt(decimal, formatter),
            Self::BeyondDecimal(text) => formatter.write_str(text),
        }
    }
}

/// Reads an [`ExactAmount`] from a JSON string or a JSON number.
///
/// - A string that a [`Decimal`] holds exactly gives [`ExactAmount::Decimal`]. A decimal literal
///   that it does not hold gives [`ExactAmount::BeyondDecimal`] with the text unchanged. A literal
///   is an optional sign, digits with an optional decimal point and an optional exponent.
/// - An integer of 64 bits gives [`ExactAmount::Decimal`].
/// - A number with a fraction, or one beyond 64 bits, reaches this function as an `f64` in the
///   default build of `serde_json`. It gives [`ExactAmount::Decimal`] when a [`Decimal`] holds
///   the shortest text of that `f64` exactly, and an error otherwise, because that text is not the
///   one the venue sent. With the `arbitrary_precision` feature of `serde_json` on, such a number
///   arrives as the text of its literal and reads as a string does.
///
/// # Errors
///
/// Fails on `null`, on an empty string, on text that is not a decimal, and in the default build
/// of `serde_json` on a bare number that no [`Decimal`] holds.
///
/// # Examples
///
/// ```
/// use hfat_core::lenient::{ExactAmount, exact_amount_from_str_or_number};
/// use rust_decimal::Decimal;
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// struct Limit {
///     #[serde(deserialize_with = "exact_amount_from_str_or_number")]
///     maximum: ExactAmount,
/// }
///
/// let small: Limit = serde_json::from_str(r#"{"maximum": "250.5"}"#).unwrap();
/// let large: Limit =
///     serde_json::from_str(r#"{"maximum": "12345678901234567890123456789012"}"#).unwrap();
/// assert_eq!(small.maximum.decimal(), Some(Decimal::new(2505, 1)));
/// assert_eq!(large.maximum.decimal(), None);
/// assert_eq!(large.maximum.text(), "12345678901234567890123456789012");
/// ```
pub fn exact_amount_from_str_or_number<'de, D>(deserializer: D) -> Result<ExactAmount, D::Error>
where
    D: Deserializer<'de>,
{
    deserializer.deserialize_any(ExactAmountVisitor)
}

/// Reads an `Option<ExactAmount>` from a JSON string, a JSON number, `null` or an empty string.
///
/// `null` and the empty string give `None`. Everything else reads as in
/// [`exact_amount_from_str_or_number`]. A key that is absent from the object does not call a
/// `deserialize_with` function, so the field also needs `#[serde(default)]`. That default is
/// `None`, and it states that the venue sent nothing.
///
/// # Errors
///
/// Fails on text that is not a decimal, and in the default build of `serde_json` on a bare
/// number that no [`Decimal`] holds.
///
/// # Examples
///
/// ```
/// use hfat_core::lenient::{ExactAmount, option_exact_amount_from_str_or_number};
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// struct Network {
///     #[serde(default, deserialize_with = "option_exact_amount_from_str_or_number")]
///     withdraw_max: Option<ExactAmount>,
/// }
///
/// let absent: Network = serde_json::from_str("{}").unwrap();
/// let large: Network =
///     serde_json::from_str(r#"{"withdraw_max": "12345678901234567890123456789012"}"#).unwrap();
/// assert_eq!(absent.withdraw_max, None);
/// assert_eq!(
///     large.withdraw_max,
///     Some(ExactAmount::BeyondDecimal("12345678901234567890123456789012".to_owned()))
/// );
/// ```
pub fn option_exact_amount_from_str_or_number<'de, D>(
    deserializer: D,
) -> Result<Option<ExactAmount>, D::Error>
where
    D: Deserializer<'de>,
{
    deserializer.deserialize_any(OptionExactAmountVisitor)
}

const EXPECTING: &str = "an amount as decimal text or a number";

struct ExactAmountVisitor;

impl<'de> Visitor<'de> for ExactAmountVisitor {
    type Value = ExactAmount;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(EXPECTING)
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<ExactAmount, E> {
        match read_decimal_text(text) {
            DecimalReading::Exact(decimal) => Ok(ExactAmount::Decimal(decimal)),
            DecimalReading::BeyondDecimal => Ok(ExactAmount::BeyondDecimal(text.to_owned())),
            DecimalReading::NotDecimal(error) => Err(E::custom(format_args!(
                "the text {text:?} is not a decimal: {error}"
            ))),
        }
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<ExactAmount, E> {
        Ok(ExactAmount::Decimal(Decimal::from(value)))
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<ExactAmount, E> {
        Ok(ExactAmount::Decimal(Decimal::from(value)))
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<ExactAmount, E> {
        match read_decimal_text(&value.to_string()) {
            DecimalReading::Exact(decimal) => Ok(ExactAmount::Decimal(decimal)),
            DecimalReading::BeyondDecimal | DecimalReading::NotDecimal(_) => {
                Err(E::custom(format_args!(
                    "the number {value} reached the reader as an f64, and no Decimal holds it \
                     exactly. The arbitrary_precision feature of serde_json keeps the text of \
                     such a number"
                )))
            }
        }
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<ExactAmount, A::Error> {
        number_token(map, ExactAmountLiteral, &self)
    }
}

struct OptionExactAmountVisitor;

impl<'de> Visitor<'de> for OptionExactAmountVisitor {
    type Value = Option<ExactAmount>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an amount as decimal text or a number, an empty string or null")
    }

    fn visit_unit<E: de::Error>(self) -> Result<Option<ExactAmount>, E> {
        Ok(None)
    }

    fn visit_none<E: de::Error>(self) -> Result<Option<ExactAmount>, E> {
        Ok(None)
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Option<ExactAmount>, E> {
        if text.is_empty() {
            return Ok(None);
        }
        ExactAmountVisitor.visit_str(text).map(Some)
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Option<ExactAmount>, E> {
        ExactAmountVisitor.visit_i64(value).map(Some)
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Option<ExactAmount>, E> {
        ExactAmountVisitor.visit_u64(value).map(Some)
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Option<ExactAmount>, E> {
        ExactAmountVisitor.visit_f64(value).map(Some)
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Option<ExactAmount>, A::Error> {
        number_token(map, ExactAmountLiteral, &self).map(Some)
    }
}

struct ExactAmountLiteral;

impl<'de> DeserializeSeed<'de> for ExactAmountLiteral {
    type Value = ExactAmount;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<ExactAmount, D::Error> {
        deserializer.deserialize_str(ExactAmountVisitor)
    }
}
