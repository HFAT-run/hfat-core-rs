//! The readers of a whole number, such as a count, a time or a numeric id.

use std::fmt;
use std::marker::PhantomData;
use std::str::FromStr;

use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, Unexpected, Visitor};

use super::number_token::number_token;

/// An integer type that [`whole_number_from_str_or_number`] and
/// [`option_whole_number_from_str_or_number`] return.
///
/// The trait is implemented for `u8`, `u16`, `u32`, `u64`, `i8`, `i16`, `i32` and `i64`, and it
/// is sealed, so no other type implements it. `serde_json` hands every value of these types to
/// the readers as an integer, with or without its `arbitrary_precision` feature, so no value of
/// them passes through a float.
pub trait WholeNumber: sealed::Sealed + FromStr + TryFrom<u64> + TryFrom<i64> {}

mod sealed {
    pub trait Sealed {}
}

macro_rules! whole_number_types {
    ($($integer:ty),*) => {
        $(
            impl sealed::Sealed for $integer {}
            impl WholeNumber for $integer {}
        )*
    };
}

whole_number_types!(u8, u16, u32, u64, i8, i16, i32, i64);

/// Reads a whole number from a JSON string or a JSON integer.
///
/// A string is parsed as the target type, so `"42"` and `42` give the same value. No float stands
/// between the venue and the value, so an id above 2^53 keeps every digit.
///
/// With the `arbitrary_precision` feature of `serde_json` on, `serde_json` hands an integer of up
/// to 64 bits over as an integer, as without the feature, and any other number as the text of its
/// literal. The reader parses that text as it parses a string, so a number with a fraction or an
/// exponent, or one outside the target type, fails in both builds. The one difference is `-0`: the
/// default parser hands it over as a float, which fails, and with the feature its text reads as
/// `0` for a signed type.
///
/// # Errors
///
/// Fails on `null`, on an empty string, on text that is not a whole number, on a number with a
/// fraction or an exponent, and on a value outside the target type.
///
/// # Examples
///
/// ```
/// use hfat_core::lenient::whole_number_from_str_or_number;
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// struct Trade {
///     #[serde(deserialize_with = "whole_number_from_str_or_number")]
///     id: u64,
/// }
///
/// let quoted: Trade = serde_json::from_str(r#"{"id": "9007199254740993"}"#).unwrap();
/// let bare: Trade = serde_json::from_str(r#"{"id": 9007199254740993}"#).unwrap();
/// assert_eq!(quoted.id, 9_007_199_254_740_993);
/// assert_eq!(bare.id, 9_007_199_254_740_993);
/// ```
pub fn whole_number_from_str_or_number<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: WholeNumber,
{
    deserializer.deserialize_any(WholeNumberVisitor(PhantomData))
}

/// Reads an `Option` of a whole number from a JSON string, a JSON integer or `null`.
///
/// `null` gives `None`. Everything else reads as in [`whole_number_from_str_or_number`], so an
/// empty string fails. For a venue that writes `""` where a field has no value, use
/// [`option_whole_number_from_str_or_number_or_empty`]. A key that is absent from the object does not call a `deserialize_with`
/// function, so the field also needs `#[serde(default)]`. That default is `None`, and it states
/// that the venue sent nothing.
///
/// # Errors
///
/// Fails on an empty string, on text that is not a whole number, on a number with a fraction or
/// an exponent, and on a value outside the target type.
///
/// # Examples
///
/// ```
/// use hfat_core::lenient::option_whole_number_from_str_or_number;
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// struct Fill {
///     #[serde(default, deserialize_with = "option_whole_number_from_str_or_number")]
///     update_time: Option<i64>,
/// }
///
/// let absent: Fill = serde_json::from_str("{}").unwrap();
/// let set: Fill = serde_json::from_str(r#"{"update_time": "1793190102"}"#).unwrap();
/// assert_eq!(absent.update_time, None);
/// assert_eq!(set.update_time, Some(1_793_190_102));
/// ```
pub fn option_whole_number_from_str_or_number<'de, D, T>(
    deserializer: D,
) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: WholeNumber,
{
    deserializer.deserialize_any(OptionWholeNumberVisitor(PhantomData))
}

/// Reads an `Option` of a whole number from a JSON string, a JSON integer or `null`, with an
/// empty string read as `None`.
///
/// It is for a venue that writes `""` where a field has no value. `null` and the empty string
/// give `None`. Everything else reads as in [`whole_number_from_str_or_number`], so any other
/// text that is not a whole number fails. A key that is absent from the object does not call a
/// `deserialize_with` function, so the field also needs `#[serde(default)]`. That default is
/// `None`, and it states that the venue sent nothing.
///
/// # Errors
///
/// Fails on non-empty text that is not a whole number, on a number with a fraction or an
/// exponent, and on a value outside the target type.
///
/// # Examples
///
/// ```
/// use hfat_core::lenient::option_whole_number_from_str_or_number_or_empty;
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// struct Order {
///     #[serde(default, deserialize_with = "option_whole_number_from_str_or_number_or_empty")]
///     fill_time: Option<i64>,
/// }
///
/// let empty: Order = serde_json::from_str(r#"{"fill_time": ""}"#).unwrap();
/// let set: Order = serde_json::from_str(r#"{"fill_time": "1793190102"}"#).unwrap();
/// assert_eq!(empty.fill_time, None);
/// assert_eq!(set.fill_time, Some(1_793_190_102));
/// ```
pub fn option_whole_number_from_str_or_number_or_empty<'de, D, T>(
    deserializer: D,
) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: WholeNumber,
{
    deserializer.deserialize_any(OptionWholeNumberOrEmptyVisitor(PhantomData))
}

const EXPECTING: &str = "a whole number as text or a number";

struct WholeNumberVisitor<T>(PhantomData<T>);

impl<'de, T: WholeNumber> Visitor<'de> for WholeNumberVisitor<T> {
    type Value = T;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(EXPECTING)
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<T, E> {
        T::try_from(value).map_err(|_| E::invalid_value(Unexpected::Unsigned(value), &self))
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<T, E> {
        T::try_from(value).map_err(|_| E::invalid_value(Unexpected::Signed(value), &self))
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<T, E> {
        text.parse()
            .map_err(|_| E::invalid_value(Unexpected::Str(text), &self))
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
        number_token(map, WholeNumberLiteral(PhantomData), &self)
    }
}

struct OptionWholeNumberVisitor<T>(PhantomData<T>);

impl<'de, T: WholeNumber> Visitor<'de> for OptionWholeNumberVisitor<T> {
    type Value = Option<T>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a whole number as text or a number, or null")
    }

    fn visit_unit<E: de::Error>(self) -> Result<Option<T>, E> {
        Ok(None)
    }

    fn visit_none<E: de::Error>(self) -> Result<Option<T>, E> {
        Ok(None)
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Option<T>, E> {
        WholeNumberVisitor(PhantomData).visit_u64(value).map(Some)
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Option<T>, E> {
        WholeNumberVisitor(PhantomData).visit_i64(value).map(Some)
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Option<T>, E> {
        WholeNumberVisitor(PhantomData).visit_str(text).map(Some)
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Option<T>, A::Error> {
        number_token(map, WholeNumberLiteral(PhantomData), &self).map(Some)
    }
}

struct OptionWholeNumberOrEmptyVisitor<T>(PhantomData<T>);

impl<'de, T: WholeNumber> Visitor<'de> for OptionWholeNumberOrEmptyVisitor<T> {
    type Value = Option<T>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a whole number as text or a number, an empty string or null")
    }

    fn visit_unit<E: de::Error>(self) -> Result<Option<T>, E> {
        Ok(None)
    }

    fn visit_none<E: de::Error>(self) -> Result<Option<T>, E> {
        Ok(None)
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Option<T>, E> {
        OptionWholeNumberVisitor(PhantomData).visit_u64(value)
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Option<T>, E> {
        OptionWholeNumberVisitor(PhantomData).visit_i64(value)
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Option<T>, E> {
        if text.is_empty() {
            return Ok(None);
        }
        OptionWholeNumberVisitor(PhantomData).visit_str(text)
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Option<T>, A::Error> {
        OptionWholeNumberVisitor(PhantomData).visit_map(map)
    }
}

struct WholeNumberLiteral<T>(PhantomData<T>);

impl<'de, T: WholeNumber> DeserializeSeed<'de> for WholeNumberLiteral<T> {
    type Value = T;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<T, D::Error> {
        deserializer.deserialize_str(self)
    }
}

impl<T: WholeNumber> Visitor<'_> for WholeNumberLiteral<T> {
    type Value = T;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(EXPECTING)
    }

    fn visit_str<E: de::Error>(self, literal: &str) -> Result<T, E> {
        literal
            .parse()
            .map_err(|_| E::invalid_value(Unexpected::Other(&format!("number {literal}")), &self))
    }
}
