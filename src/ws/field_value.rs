//! [`FieldValue`], what a [`Field`](super::Field) can hold, and its implementations.
//!
//! An amount and a whole number read through the readers of [`lenient`](crate::lenient), so a
//! value means the same in a WebSocket message as in a REST answer.

use std::fmt;

use rust_decimal::Decimal;
use serde::Deserialize;
use serde::de::value::{Error as ValueError, MapAccessDeserializer, MapDeserializer};
use serde::de::{Deserializer, IgnoredAny, MapAccess, Visitor};
use serde::forward_to_deserialize_any;

use crate::lenient::number_token::ARBITRARY_PRECISION_NUMBER_KEY;
use crate::lenient::{
    ExactAmount, option_decimal_from_str_or_number, option_exact_amount_from_str_or_number,
    option_whole_number_from_str_or_number_or_empty,
};

/// A JSON value that is not an array, an object or `null`, as the decoder hands it over.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Scalar<'a> {
    /// A string.
    Text(&'a str),
    /// An integer that is not negative.
    Unsigned(u64),
    /// A negative integer.
    Signed(i64),
    /// A number with a fraction or an exponent, or beyond 64 bits.
    Float(f64),
    /// The digits of a number that the decoder did not convert. `serde_json` hands over a number
    /// that is not an integer of 64 bits like this when its feature `arbitrary_precision` is on.
    Literal(&'a str),
    /// A boolean.
    Bool(bool),
}

/// Writes the value as text, a string without quotes.
impl fmt::Display for Scalar<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) | Self::Literal(text) => formatter.write_str(text),
            Self::Unsigned(number) => number.fmt(formatter),
            Self::Signed(number) => number.fmt(formatter),
            Self::Float(number) => number.fmt(formatter),
            Self::Bool(value) => value.fmt(formatter),
        }
    }
}

/// The value does not fit the type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotReadable;

/// A type that a [`Field`](super::Field) can hold.
///
/// Every enum of [`unknown_token_enum!`](crate::unknown_token_enum) and
/// [`unknown_code_enum!`](crate::unknown_code_enum) implements it when the feature `ws` is on.
pub trait FieldValue: Sized {
    /// Reads a scalar.
    ///
    /// `Ok(None)` means that the venue wrote no value, for example `""` for a number.
    ///
    /// # Errors
    ///
    /// The scalar is not a value of the type.
    fn from_scalar(scalar: Scalar<'_>) -> Result<Option<Self>, NotReadable>;

    /// Reads an object. `Ok(None)` means that the object is not a value of the type.
    ///
    /// An implementation reads the object to its end. The default does so and returns `None`.
    ///
    /// # Errors
    ///
    /// The decoder failed. The whole message fails then, so an object that is a type of its own
    /// must hold only fields that cannot fail, which are [`Field`](super::Field)s.
    fn from_object<'de, A: MapAccess<'de>>(mut object: A) -> Result<Option<Self>, A::Error> {
        while object.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
        Ok(None)
    }
}

/// Not part of the public interface. A venue crate implements [`FieldValue::from_object`] with it
/// for a struct whose fields are all [`Field`](super::Field)s.
#[doc(hidden)]
pub fn object_as<'de, T: Deserialize<'de>, A: MapAccess<'de>>(
    object: A,
) -> Result<Option<T>, A::Error> {
    T::deserialize(MapAccessDeserializer::new(object)).map(Some)
}

impl FieldValue for Decimal {
    fn from_scalar(scalar: Scalar<'_>) -> Result<Option<Self>, NotReadable> {
        option_decimal_from_str_or_number(ScalarDeserializer(scalar)).map_err(|_| NotReadable)
    }
}

impl FieldValue for ExactAmount {
    fn from_scalar(scalar: Scalar<'_>) -> Result<Option<Self>, NotReadable> {
        option_exact_amount_from_str_or_number(ScalarDeserializer(scalar)).map_err(|_| NotReadable)
    }
}

impl FieldValue for u64 {
    fn from_scalar(scalar: Scalar<'_>) -> Result<Option<Self>, NotReadable> {
        option_whole_number_from_str_or_number_or_empty(ScalarDeserializer(scalar))
            .map_err(|_| NotReadable)
    }
}

impl FieldValue for i64 {
    fn from_scalar(scalar: Scalar<'_>) -> Result<Option<Self>, NotReadable> {
        option_whole_number_from_str_or_number_or_empty(ScalarDeserializer(scalar))
            .map_err(|_| NotReadable)
    }
}

impl FieldValue for bool {
    fn from_scalar(scalar: Scalar<'_>) -> Result<Option<Self>, NotReadable> {
        match scalar {
            Scalar::Bool(value) => Ok(Some(value)),
            Scalar::Text("") => Ok(None),
            _ => Err(NotReadable),
        }
    }
}

/// An empty string is a value here.
impl FieldValue for String {
    fn from_scalar(scalar: Scalar<'_>) -> Result<Option<Self>, NotReadable> {
        match scalar {
            Scalar::Text(text) => Ok(Some(text.to_owned())),
            _ => Err(NotReadable),
        }
    }
}

struct ScalarDeserializer<'a>(Scalar<'a>);

impl<'de> Deserializer<'de> for ScalarDeserializer<'_> {
    type Error = ValueError;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, ValueError> {
        match self.0 {
            Scalar::Text(text) => visitor.visit_str(text),
            Scalar::Unsigned(number) => visitor.visit_u64(number),
            Scalar::Signed(number) => visitor.visit_i64(number),
            Scalar::Float(number) => visitor.visit_f64(number),
            Scalar::Bool(value) => visitor.visit_bool(value),
            Scalar::Literal(literal) => {
                let entry = (ARBITRARY_PRECISION_NUMBER_KEY, literal.to_owned());
                visitor.visit_map(MapDeserializer::new(std::iter::once(entry)))
            }
        }
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf option
        unit unit_struct newtype_struct seq tuple tuple_struct map struct enum identifier
        ignored_any
    }
}
