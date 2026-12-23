//! The readers of a [`Decimal`] amount.

use std::fmt;

use rust_decimal::Decimal;
use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, Visitor};

use super::decimal_text::{DecimalReading, read_decimal_text, read_number_literal};
use super::number_token::number_token;

/// Reads a [`Decimal`] from a JSON string or a JSON number.
///
/// A string is parsed exactly, including an exponent such as `"3.825e-9"`. A string whose value
/// no [`Decimal`] holds is refused and never rounded: a magnitude above `Decimal::MAX`, or a
/// digit past the 28th decimal place or the 29th significant digit that is not zero. Read a field
/// that a venue sends beyond a [`Decimal`] as [`ExactAmount`](super::ExactAmount).
///
/// A number without quotes is rounded to 28 decimal places when it has more, to the nearest value
/// and half away from zero, so it moves by at most `5e-29`. A remainder of floating-point
/// arithmetic such as `-1.4210854715202004e-14` reads as `-0.0000000000000142108547152020`, and a
/// number closer to zero than `5e-29` reads as zero. A number is refused when no [`Decimal`] holds
/// it after this rounding: a magnitude above `Decimal::MAX`, or more digits than a [`Decimal`]
/// holds. A string is never rounded.
///
/// An integer of 64 bits is exact. A number with a fractional part reaches this function as an
/// `f64`, because the JSON parser decodes it first. The helper reads the shortest decimal text
/// that stands for that `f64`, so a literal of up to 15 significant digits and at most 28 decimal
/// places comes back exactly. A literal with more digits can lose digits. Enable the
/// `float_roundtrip` feature of `serde_json` to make the parse itself correct for every literal
/// that fits an `f64`. A venue that sends more digits than an `f64` holds must send a string.
///
/// With the `arbitrary_precision` feature of `serde_json` on, a number that is not an integer
/// of 64 bits reaches this function as the text of its literal, and the helper reads that
/// text. No `f64` stands between the venue and the [`Decimal`], so every digit that a
/// [`Decimal`] can hold survives, and the literal is rounded and refused by the rule above for a
/// number without quotes. A number that the default parser reads exactly gives the same value in
/// both builds.
///
/// # Errors
///
/// Fails on `null`, on an empty string, on text that is not a decimal, on a string whose value no
/// [`Decimal`] holds, and on a number without quotes that no [`Decimal`] holds after the rounding.
///
/// # Examples
///
/// ```
/// use hfat_core::lenient::decimal_from_str_or_number;
/// use rust_decimal::Decimal;
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// struct Ticker {
///     #[serde(deserialize_with = "decimal_from_str_or_number")]
///     price: Decimal,
/// }
///
/// let quoted: Ticker = serde_json::from_str(r#"{"price": "0.10000000"}"#).unwrap();
/// let bare: Ticker = serde_json::from_str(r#"{"price": 0.1}"#).unwrap();
/// assert_eq!(quoted.price, bare.price);
/// ```
pub fn decimal_from_str_or_number<'de, D>(deserializer: D) -> Result<Decimal, D::Error>
where
    D: Deserializer<'de>,
{
    deserializer.deserialize_any(DecimalVisitor)
}

/// Reads an `Option<Decimal>` from a JSON string, a JSON number, `null` or an empty string.
///
/// `null` and the empty string give `None`. Everything else reads as in
/// [`decimal_from_str_or_number`], so a string is never rounded, and a number without quotes is
/// rounded only past its 28th decimal place. A key that is absent from the object does not call a
/// `deserialize_with` function, so the field also needs `#[serde(default)]`. That default is
/// `None`, and it states that the venue sent nothing.
///
/// # Errors
///
/// Fails on text that is not a decimal, on a string whose value no [`Decimal`] holds, and on a
/// number without quotes that no [`Decimal`] holds after the rounding.
///
/// # Examples
///
/// ```
/// use hfat_core::lenient::option_decimal_from_str_or_number;
/// use rust_decimal::Decimal;
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// struct StopOrder {
///     #[serde(default, deserialize_with = "option_decimal_from_str_or_number")]
///     stop_price: Option<Decimal>,
/// }
///
/// let absent: StopOrder = serde_json::from_str("{}").unwrap();
/// let empty: StopOrder = serde_json::from_str(r#"{"stop_price": ""}"#).unwrap();
/// let set: StopOrder = serde_json::from_str(r#"{"stop_price": "1.5"}"#).unwrap();
/// assert_eq!(absent.stop_price, None);
/// assert_eq!(empty.stop_price, None);
/// assert_eq!(set.stop_price, Some(Decimal::new(15, 1)));
/// ```
pub fn option_decimal_from_str_or_number<'de, D>(
    deserializer: D,
) -> Result<Option<Decimal>, D::Error>
where
    D: Deserializer<'de>,
{
    deserializer.deserialize_any(OptionDecimalVisitor)
}

struct DecimalVisitor;

impl<'de> Visitor<'de> for DecimalVisitor {
    type Value = Decimal;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a decimal as a non-empty string or a number")
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Decimal, E> {
        match read_decimal_text(text) {
            DecimalReading::Exact(decimal) => Ok(decimal),
            DecimalReading::BeyondDecimal => Err(E::custom(format_args!(
                "no Decimal holds the amount {text} without rounding, so it is refused. Read \
                 such a field as hfat_core::lenient::ExactAmount"
            ))),
            DecimalReading::NotDecimal(error) => Err(E::custom(error)),
        }
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Decimal, E> {
        Ok(Decimal::from(value))
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Decimal, E> {
        Ok(Decimal::from(value))
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Decimal, E> {
        match read_number_literal(&value.to_string()) {
            DecimalReading::Exact(decimal) => Ok(decimal),
            DecimalReading::BeyondDecimal => Err(E::custom(format_args!(
                "no Decimal holds the number {value}, so it is refused"
            ))),
            DecimalReading::NotDecimal(error) => Err(E::custom(error)),
        }
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Decimal, A::Error> {
        number_token(map, NumberLiteral, &self)
    }
}

struct OptionDecimalVisitor;

impl<'de> Visitor<'de> for OptionDecimalVisitor {
    type Value = Option<Decimal>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a decimal as a string or a number, an empty string or null")
    }

    fn visit_unit<E: de::Error>(self) -> Result<Option<Decimal>, E> {
        Ok(None)
    }

    fn visit_none<E: de::Error>(self) -> Result<Option<Decimal>, E> {
        Ok(None)
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Option<Decimal>, E> {
        if text.is_empty() {
            return Ok(None);
        }
        DecimalVisitor.visit_str(text).map(Some)
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Option<Decimal>, E> {
        DecimalVisitor.visit_i64(value).map(Some)
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Option<Decimal>, E> {
        DecimalVisitor.visit_u64(value).map(Some)
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Option<Decimal>, E> {
        DecimalVisitor.visit_f64(value).map(Some)
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Option<Decimal>, A::Error> {
        number_token(map, NumberLiteral, &self).map(Some)
    }
}

struct NumberLiteral;

impl<'de> DeserializeSeed<'de> for NumberLiteral {
    type Value = Decimal;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Decimal, D::Error> {
        deserializer.deserialize_str(self)
    }
}

impl Visitor<'_> for NumberLiteral {
    type Value = Decimal;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the literal of a number")
    }

    fn visit_str<E: de::Error>(self, literal: &str) -> Result<Decimal, E> {
        match read_number_literal(literal) {
            DecimalReading::Exact(decimal) => Ok(decimal),
            DecimalReading::BeyondDecimal => Err(E::custom(format_args!(
                "no Decimal holds the number {literal}, so it is refused. Read such a field as \
                 hfat_core::lenient::ExactAmount"
            ))),
            DecimalReading::NotDecimal(error) => Err(E::custom(error)),
        }
    }
}
