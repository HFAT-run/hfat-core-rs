//! The form in which `serde_json` hands over a number when its `arbitrary_precision` feature is
//! on.
//!
//! The parser keeps the text of a literal that is not an integer of 64 bits and passes it to a
//! visitor as a map of one key, whose value is the text. Every reader of the `lenient` module
//! that calls `deserialize_any` reads this map through [`number_token`].

use std::fmt;

use serde::de::{self, DeserializeSeed, Deserializer, Expected, MapAccess, Unexpected, Visitor};

pub(crate) const ARBITRARY_PRECISION_NUMBER_KEY: &str = "$serde_json::private::Number";

/// Reads the number that `serde_json` passes as a map under `arbitrary_precision`, with `literal`
/// reading its text.
///
/// Any other map is an object that the venue sent where a number belongs. It fails as the
/// default `visit_map` fails, with the type that was found and the type that was expected.
pub(super) fn number_token<'de, A, S>(
    mut map: A,
    literal: S,
    expected: &dyn Expected,
) -> Result<S::Value, A::Error>
where
    A: MapAccess<'de>,
    S: DeserializeSeed<'de>,
{
    match map.next_key::<IsNumberKey>()? {
        Some(IsNumberKey(true)) => map.next_value_seed(literal),
        _ => Err(de::Error::invalid_type(Unexpected::Map, expected)),
    }
}

struct IsNumberKey(bool);

impl<'de> de::Deserialize<'de> for IsNumberKey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct KeyVisitor;

        impl Visitor<'_> for KeyVisitor {
            type Value = IsNumberKey;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a map key")
            }

            fn visit_str<E: de::Error>(self, text: &str) -> Result<IsNumberKey, E> {
                Ok(IsNumberKey(text == ARBITRARY_PRECISION_NUMBER_KEY))
            }
        }

        deserializer.deserialize_str(KeyVisitor)
    }
}
