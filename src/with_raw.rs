//! A list element with the exact JSON text that the venue sent for it.

use std::fmt;

use serde::de::{DeserializeOwned, Error as _};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;

/// One element of a venue's answer: the decoded value, and the JSON text of the element exactly
/// as the venue sent it.
///
/// A venue crate returns it from a method whose name ends in `_with_raw`, for example a list of
/// fills as `Response<Vec<WithRaw<Fill>>>`. It is for a program that keeps the venue's own record
/// of each element, for an audit, a journal or a replay. Serializing the value again does not give
/// that record, because the decoder drops the keys that the type does not name, and a number can be
/// written in more than one way.
///
/// [`raw`](Self::raw) is the bytes of the element in the body, from its first byte to its last,
/// with the spacing, the key order and the number text of the venue. The value is decoded from
/// those same bytes, so the two never disagree.
///
/// `Debug` prints the value and the length of the text, and not the text, because the text of an
/// account answer can hold a value that a log should not print, such as an API key.
///
/// # Decoding
///
/// The text is taken from the input of the `serde_json` text decoder, so `WithRaw` decodes only
/// through `serde_json::from_slice` or `serde_json::from_str`, at any depth inside the answer, also
/// under an envelope such as `{"code": 0, "data": [...]}`. Every other decoder refuses it with an
/// error and never returns a text of its own: `serde_json::from_value` (the answer read into a
/// `serde_json::Value` first), `serde_json::from_reader` and a decoder of another format. Why: a
/// `serde_json::Value` holds no original text, and a text rendered from it has other spacing,
/// sorted keys and rewritten numbers.
///
/// An element that does not decode as `T` fails the whole answer, as it does without `WithRaw`.
#[derive(Clone, PartialEq, Eq)]
pub struct WithRaw<T> {
    value: T,
    raw: Box<str>,
}

impl<T> WithRaw<T> {
    /// The decoded element.
    #[must_use]
    pub fn value(&self) -> &T {
        &self.value
    }

    /// The JSON text of the element, exactly as the venue sent it.
    #[must_use]
    pub fn raw(&self) -> &str {
        &self.raw
    }

    /// Drops the text and keeps the decoded element.
    #[must_use]
    pub fn into_value(self) -> T {
        self.value
    }

    /// Splits the element into the decoded value and the text.
    #[must_use]
    pub fn into_parts(self) -> (T, Box<str>) {
        (self.value, self.raw)
    }
}

impl<'de, T: DeserializeOwned> Deserialize<'de> for WithRaw<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = <&'de RawValue>::deserialize(deserializer)?;
        let value = serde_json::from_str(raw.get()).map_err(D::Error::custom)?;
        Ok(Self {
            value,
            raw: raw.get().into(),
        })
    }
}

impl<T: fmt::Debug> fmt::Debug for WithRaw<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WithRaw")
            .field("value", &self.value)
            .field("raw", &format_args!("<{} bytes>", self.raw.len()))
            .finish()
    }
}

#[cfg(test)]
mod tests;
