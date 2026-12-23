//! The reader of an optional token for which a venue writes an empty string.

use std::fmt;
use std::marker::PhantomData;

use serde::de::{self, Deserializer, Visitor};

/// Reads an `Option` of a token from a JSON string or `null`, with an empty string read as
/// `None`.
///
/// It is for an enum declared with [`unknown_token_enum!`](crate::unknown_token_enum) at a venue
/// that writes `""` where a field has no value. Without it such an enum reads `""` as
/// `Unknown("")`. `null` and the empty string give `None`. Every other string is converted with
/// `From<&str>`, so a token that the enum does not name is kept in its `Unknown` variant. A key
/// that is absent from the object does not call a `deserialize_with` function, so the field also
/// needs `#[serde(default)]`. That default is `None`, and it states that the venue sent nothing.
///
/// # Errors
///
/// Fails on a value that is neither a string nor `null`.
///
/// # Examples
///
/// ```
/// use hfat_core::lenient::option_token_from_str_or_empty;
/// use serde::Deserialize;
///
/// hfat_core::unknown_token_enum! {
///     /// The kind of a contract.
///     enum ContractKind {
///         /// Settled in the base currency.
///         Inverse = "inverse",
///     }
/// }
///
/// #[derive(Deserialize)]
/// struct Instrument {
///     #[serde(default, deserialize_with = "option_token_from_str_or_empty")]
///     kind: Option<ContractKind>,
/// }
///
/// let empty: Instrument = serde_json::from_str(r#"{"kind": ""}"#).unwrap();
/// let set: Instrument = serde_json::from_str(r#"{"kind": "inverse"}"#).unwrap();
/// assert_eq!(empty.kind, None);
/// assert_eq!(set.kind, Some(ContractKind::Inverse));
/// ```
pub fn option_token_from_str_or_empty<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: for<'token> From<&'token str>,
{
    deserializer.deserialize_any(OptionTokenVisitor(PhantomData))
}

struct OptionTokenVisitor<T>(PhantomData<T>);

impl<T: for<'token> From<&'token str>> Visitor<'_> for OptionTokenVisitor<T> {
    type Value = Option<T>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a string token or null")
    }

    fn visit_unit<E: de::Error>(self) -> Result<Option<T>, E> {
        Ok(None)
    }

    fn visit_none<E: de::Error>(self) -> Result<Option<T>, E> {
        Ok(None)
    }

    fn visit_str<E: de::Error>(self, token: &str) -> Result<Option<T>, E> {
        Ok((!token.is_empty()).then(|| T::from(token)))
    }
}
