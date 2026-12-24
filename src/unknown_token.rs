//! The enum pattern for values that a venue may extend at any time.
//!
//! A venue documents a list of values for a field such as the order side or the order status,
//! and adds values later without notice. A plain `enum` fails the whole response on the first
//! new value. [`unknown_token_enum!`](crate::unknown_token_enum) declares an enum that keeps
//! the new value as text instead, so the response still parses and the caller decides what an
//! unknown value means.

/// Declares an enum for a field that a venue may extend, with one variant per documented
/// token and an `Unknown` variant that keeps any other token as it arrived.
///
/// The enum is `#[non_exhaustive]` and never gets a default value. A token that the venue
/// adds later is read as `Unknown`, and a later release of the crate can turn it into a named
/// variant. Match `Unknown` explicitly wherever the value decides something, and compare tokens
/// through the generated `as_str` method when a release must not change the result.
///
/// The macro implements `Debug`, `Clone`, `PartialEq`, `Eq`, `Hash`, `Display`, `From<&str>`,
/// `serde::Serialize` and `serde::Deserialize`. The text form is the token, so `Display`
/// and `Serialize` return exactly what the venue sends. The enum reads only a JSON string. A
/// field that the venue writes as a number is declared with
/// [`unknown_code_enum!`](crate::unknown_code_enum).
///
/// A variant can name other spellings of its token after `|`, for a venue that writes one value
/// in more than one way: `CancelMaker = "CANCEL_MAKER" | "cancel_maker"`. The enum reads each
/// spelling as the variant, and `as_str`, `Display` and `Serialize` write the first one. So a
/// value read in another spelling is written back in the first.
///
/// # Examples
///
/// ```
/// hfat_core::unknown_token_enum! {
///     /// The side of an order.
///     pub enum Side {
///         /// The order buys.
///         Buy = "BUY",
///         /// The order sells.
///         Sell = "SELL",
///     }
/// }
///
/// let known: Side = serde_json::from_str(r#""BUY""#).unwrap();
/// assert_eq!(known, Side::Buy);
///
/// let unknown: Side = serde_json::from_str(r#""SELL_SHORT""#).unwrap();
/// assert_eq!(unknown, Side::Unknown("SELL_SHORT".to_owned()));
/// assert_eq!(unknown.as_str(), "SELL_SHORT");
/// ```
#[macro_export]
macro_rules! unknown_token_enum {
    (
        $(#[$enum_meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident = $token:literal $(| $other_spelling:literal)*
            ),+ $(,)?
        }
    ) => {
        $(#[$enum_meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        $vis enum $name {
            $(
                $(#[$variant_meta])*
                $variant,
            )+
            /// A token that this release does not know, exactly as the venue sent it.
            Unknown(::std::string::String),
        }

        impl $name {
            /// The token as the venue writes it.
            #[must_use]
            pub fn as_str(&self) -> &str {
                match self {
                    $(Self::$variant => $token,)+
                    Self::Unknown(token) => token,
                }
            }
        }

        impl ::std::convert::From<&str> for $name {
            fn from(token: &str) -> Self {
                match token {
                    $($token $(| $other_spelling)* => Self::$variant,)+
                    other => Self::Unknown(other.to_owned()),
                }
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                formatter.write_str(self.as_str())
            }
        }

        impl $crate::__private::serde::Serialize for $name {
            fn serialize<S>(&self, serializer: S) -> ::std::result::Result<S::Ok, S::Error>
            where
                S: $crate::__private::serde::Serializer,
            {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> $crate::__private::serde::Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> ::std::result::Result<Self, D::Error>
            where
                D: $crate::__private::serde::Deserializer<'de>,
            {
                struct TokenVisitor;

                impl $crate::__private::serde::de::Visitor<'_> for TokenVisitor {
                    type Value = $name;

                    fn expecting(
                        &self,
                        formatter: &mut ::std::fmt::Formatter<'_>,
                    ) -> ::std::fmt::Result {
                        formatter.write_str("a string token")
                    }

                    fn visit_str<E>(self, token: &str) -> ::std::result::Result<$name, E>
                    where
                        E: $crate::__private::serde::de::Error,
                    {
                        ::std::result::Result::Ok($name::from(token))
                    }
                }

                deserializer.deserialize_str(TokenVisitor)
            }
        }

        $crate::__token_field_value!($name);
    };
}

/// Not part of the public interface. [`unknown_token_enum!`] implements `ws::FieldValue` with it.
/// The macro runs in the crate that declares the enum, whose features do not say whether this
/// crate has `ws`.
#[cfg(feature = "ws")]
#[doc(hidden)]
#[macro_export]
macro_rules! __token_field_value {
    ($name:ident) => {
        impl $crate::ws::FieldValue for $name {
            fn from_scalar(
                scalar: $crate::ws::Scalar<'_>,
            ) -> ::std::result::Result<::std::option::Option<Self>, $crate::ws::NotReadable> {
                let $crate::ws::Scalar::Text(token) = scalar else {
                    return ::std::result::Result::Err($crate::ws::NotReadable);
                };
                ::std::result::Result::Ok(match Self::from(token) {
                    Self::Unknown(token) if token.is_empty() => ::std::option::Option::None,
                    value => ::std::option::Option::Some(value),
                })
            }
        }
    };
}

/// Not part of the public interface. Without the feature `ws` there is no trait to implement.
#[cfg(not(feature = "ws"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __token_field_value {
    ($name:ident) => {};
}
