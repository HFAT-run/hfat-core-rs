//! [`Field`], a field of a message whose failure does not cost the message.

use std::any::type_name;
use std::fmt;
use std::marker::PhantomData;

use serde::Deserialize;
use serde::de::{
    self, DeserializeSeed, Deserializer, IgnoredAny, IntoDeserializer, MapAccess, SeqAccess,
    Visitor,
};

use super::{FieldValue, Scalar};
use crate::lenient::number_token::ARBITRARY_PRECISION_NUMBER_KEY;

/// A field that does not fail its message when its value cannot be read.
///
/// A message of a WebSocket channel can carry a price that a program needs beside a field that the
/// program does not read. When the venue changes the type of that other field, the program still
/// gets the price. The fields that identify the message or give it its meaning, such as a sequence
/// number, a price level or the size of a position, are plain types, and a message in which one of
/// them cannot be read is an error.
///
/// The three variants stay three different facts, so an unreadable value never looks like a value
/// that the venue did not send. A field of this type needs no `serde` attribute for an absent key.
///
/// With the feature `strict-fields` a value that cannot be read is an error and never
/// [`Field::Unreadable`]. It is for a check that looks for changes of the venue. Cargo turns a
/// feature on for the whole program, so a program that reads live data leaves it off.
///
/// # Examples
///
/// ```
/// use hfat_core::ws::Field;
/// use rust_decimal::Decimal;
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// struct Ticker {
///     id: u64,
///     index_price: Field<Decimal>,
///     basis: Field<Decimal>,
/// }
///
/// let ticker: Ticker = serde_json::from_str(r#"{"id": 3, "index_price": "70200.5"}"#).unwrap();
/// assert_eq!(ticker.index_price.value(), Some(&Decimal::new(702_005, 1)));
/// assert_eq!(ticker.basis, Field::Absent);
///
/// # #[cfg(not(feature = "strict-fields"))]
/// # {
/// // The id is still there when the venue sends a basis of another type.
/// let ticker: Ticker = serde_json::from_str(r#"{"id": 3, "basis": {"spot": 5}}"#).unwrap();
/// assert_eq!(ticker.id, 3);
/// assert!(ticker.basis.is_unreadable());
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Field<T> {
    /// The venue sent no value: the key is absent, or it holds `null`, or it holds `""` and the
    /// type has no empty value.
    Absent,
    /// The value.
    Value(T),
    /// The venue sent something that is not a `T`.
    Unreadable(UnreadableField),
}

impl<T> Field<T> {
    /// The value.
    ///
    /// - none: the venue sent no value, or [`is_unreadable`](Self::is_unreadable) is `true`.
    #[must_use]
    pub fn value(&self) -> Option<&T> {
        match self {
            Self::Value(value) => Some(value),
            Self::Absent | Self::Unreadable(_) => None,
        }
    }

    /// Whether the venue sent something that is not a `T`.
    #[must_use]
    pub fn is_unreadable(&self) -> bool {
        matches!(self, Self::Unreadable(_))
    }
}

/// What stood in a [`Field`] that could not be read.
///
/// `Debug` does not print the text, because an account message can hold a value that a log should
/// not print.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct UnreadableField {
    /// The value as text: a string without its quotes, a number or a boolean. A number with a
    /// fraction can have another spelling than the venue sent, because the decoder can read it as
    /// an `f64` first.
    ///
    /// - none: the venue sent an array or an object.
    pub text: Option<String>,
}

impl fmt::Debug for UnreadableField {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("UnreadableField")
            .finish_non_exhaustive()
    }
}

impl<'de, T: FieldValue> Deserialize<'de> for Field<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_option(FieldVisitor(PhantomData))
    }
}

struct FieldVisitor<T>(PhantomData<T>);

impl<T: FieldValue> FieldVisitor<T> {
    fn read<E: de::Error>(scalar: Scalar<'_>) -> Result<Field<T>, E> {
        match T::from_scalar(scalar) {
            Ok(Some(value)) => Ok(Field::Value(value)),
            Ok(None) => Ok(Field::Absent),
            Err(_) => Self::unreadable(Some(scalar.to_string())),
        }
    }

    fn unreadable<E: de::Error>(text: Option<String>) -> Result<Field<T>, E> {
        if cfg!(feature = "strict-fields") {
            return Err(E::custom(format_args!(
                "{} cannot be read as {}",
                text.as_deref().unwrap_or("an array or an object"),
                type_name::<T>()
            )));
        }
        Ok(Field::Unreadable(UnreadableField { text }))
    }
}

impl<'de, T: FieldValue> Visitor<'de> for FieldVisitor<T> {
    type Value = Field<T>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("any JSON value")
    }

    fn visit_none<E: de::Error>(self) -> Result<Field<T>, E> {
        Ok(Field::Absent)
    }

    fn visit_unit<E: de::Error>(self) -> Result<Field<T>, E> {
        Ok(Field::Absent)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Field<T>, D::Error> {
        deserializer.deserialize_any(self)
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Field<T>, E> {
        Self::read(Scalar::Bool(value))
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Field<T>, E> {
        Self::read(Scalar::Text(text))
    }

    fn visit_u64<E: de::Error>(self, number: u64) -> Result<Field<T>, E> {
        Self::read(Scalar::Unsigned(number))
    }

    fn visit_i64<E: de::Error>(self, number: i64) -> Result<Field<T>, E> {
        Self::read(Scalar::Signed(number))
    }

    fn visit_u128<E: de::Error>(self, number: u128) -> Result<Field<T>, E> {
        Self::read(Scalar::Literal(&number.to_string()))
    }

    fn visit_i128<E: de::Error>(self, number: i128) -> Result<Field<T>, E> {
        Self::read(Scalar::Literal(&number.to_string()))
    }

    fn visit_f64<E: de::Error>(self, number: f64) -> Result<Field<T>, E> {
        Self::read(Scalar::Float(number))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut array: A) -> Result<Field<T>, A::Error> {
        while array.next_element::<IgnoredAny>()?.is_some() {}
        Self::unreadable(None)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut object: A) -> Result<Field<T>, A::Error> {
        let first_key = match object.next_key()? {
            Some(FirstKey::Number) => {
                let literal: String = object.next_value()?;
                return Self::read(Scalar::Literal(&literal));
            }
            Some(FirstKey::Other(key)) => Some(key),
            None => None,
        };
        match T::from_object(WithFirstKey { first_key, object })? {
            Some(value) => Ok(Field::Value(value)),
            None => Self::unreadable(None),
        }
    }
}

enum FirstKey {
    Number,
    Other(String),
}

impl<'de> Deserialize<'de> for FirstKey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct KeyVisitor;

        impl Visitor<'_> for KeyVisitor {
            type Value = FirstKey;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a map key")
            }

            fn visit_str<E: de::Error>(self, key: &str) -> Result<FirstKey, E> {
                Ok(if key == ARBITRARY_PRECISION_NUMBER_KEY {
                    FirstKey::Number
                } else {
                    FirstKey::Other(key.to_owned())
                })
            }
        }

        deserializer.deserialize_str(KeyVisitor)
    }
}

struct WithFirstKey<A> {
    first_key: Option<String>,
    object: A,
}

impl<'de, A: MapAccess<'de>> MapAccess<'de> for WithFirstKey<A> {
    type Error = A::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, A::Error> {
        match self.first_key.take() {
            Some(key) => seed.deserialize(key.into_deserializer()).map(Some),
            None => self.object.next_key_seed(seed),
        }
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, A::Error> {
        self.object.next_value_seed(seed)
    }
}
