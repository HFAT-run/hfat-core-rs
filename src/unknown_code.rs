//! The enum pattern for numbers that a venue may extend at any time.
//!
//! Some venues write an enumerated field as a number, for example a position type `1` or `2`,
//! and most venues write their error codes as numbers.
//! [`unknown_code_enum!`](crate::unknown_code_enum) is the form of
//! [`unknown_token_enum!`](crate::unknown_token_enum) for such a field: it keeps a number that
//! this release does not name, so the response still parses and the caller decides what an
//! unknown number means.

/// Declares an enum for a field that a venue writes as an integer and may extend, with one
/// variant per documented number and an `Unknown` variant that keeps any other number.
///
/// It is the form of [`unknown_token_enum!`](crate::unknown_token_enum) for a number, and it
/// also declares the error codes of a venue. Each line is `Variant = number`, with the variant's
/// doc comment above it. A line can add the name that the venue gives the number, as in
/// `InvalidTimestamp = -1021 "INVALID_TIMESTAMP"`, and the generated `name` method returns it.
/// The enum is `#[non_exhaustive]` and never gets a default value. A number that the venue adds
/// later is read as `Unknown`, and a later release of the crate can turn it into a named
/// variant. Match `Unknown` explicitly wherever the value decides something, and compare numbers
/// through the generated `code` method when a release must not change the result.
///
/// The macro implements `Debug`, `Clone`, `Copy`, `PartialEq`, `Eq`, `Hash`, `Display`,
/// `From<i64>`, `serde::Serialize` and `serde::Deserialize`. The number is an `i64`. `Display`
/// writes the number, followed by a space and the venue's name when the line gives one.
/// `Serialize` writes the number as a JSON integer. The enum reads only a JSON integer: a string
/// such as `"1"`, a number with a fraction and an integer outside the range of `i64` fail.
///
/// A number that appears twice makes an unreachable arm in `From<i64>`, which the compiler
/// reports as an unreachable pattern.
///
/// # Examples
///
/// ```
/// hfat_core::unknown_code_enum! {
///     /// The type of a position.
///     pub enum PositionType {
///         /// A long position.
///         Long = 1,
///         /// A short position.
///         Short = 2,
///     }
/// }
///
/// let known: PositionType = serde_json::from_str("1").unwrap();
/// assert_eq!(known, PositionType::Long);
///
/// let unknown: PositionType = serde_json::from_str("3").unwrap();
/// assert_eq!(unknown, PositionType::Unknown(3));
/// assert_eq!(unknown.code(), 3);
///
/// assert!(serde_json::from_str::<PositionType>(r#""1""#).is_err());
/// ```
///
/// The error codes of a venue, with the venue's names where it gives one:
///
/// ```
/// hfat_core::unknown_code_enum! {
///     /// An error code of the venue.
///     pub enum ErrorCode {
///         /// The timestamp of the request is outside the window that the venue accepts.
///         InvalidTimestamp = -1021 "INVALID_TIMESTAMP",
///         /// A code that the venue documents without a name.
///         Code4166 = -4166,
///     }
/// }
///
/// assert_eq!(ErrorCode::from(-1021).name(), Some("INVALID_TIMESTAMP"));
/// assert_eq!(ErrorCode::from(-1021).to_string(), "-1021 INVALID_TIMESTAMP");
/// assert_eq!(ErrorCode::from(-4166).name(), None);
/// assert_eq!(ErrorCode::from(-4166).to_string(), "-4166");
/// assert_eq!(ErrorCode::from(-9).name(), None);
/// ```
#[macro_export]
macro_rules! unknown_code_enum {
    (
        $(#[$enum_meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident = $code:literal $($vendor_name:literal)?
            ),+ $(,)?
        }
    ) => {
        $(#[$enum_meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        $vis enum $name {
            $(
                $(#[$variant_meta])*
                $variant,
            )+
            /// A number that this release does not name, exactly as the venue sent it.
            Unknown(i64),
        }

        impl $name {
            /// The number as the venue writes it.
            #[must_use]
            pub const fn code(&self) -> i64 {
                match self {
                    $(Self::$variant => $code,)+
                    Self::Unknown(code) => *code,
                }
            }

            /// The name that the venue gives the number, for example the name of an error code.
            ///
            /// - none: a number that this release does not name, or a number to which the venue
            ///   gives no name.
            #[must_use]
            pub const fn name(&self) -> ::std::option::Option<&'static str> {
                match self {
                    $(Self::$variant => $crate::__unknown_code_name!($($vendor_name)?),)+
                    Self::Unknown(_) => ::std::option::Option::None,
                }
            }
        }

        impl ::std::convert::From<i64> for $name {
            fn from(code: i64) -> Self {
                match code {
                    $($code => Self::$variant,)+
                    other => Self::Unknown(other),
                }
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                match self.name() {
                    ::std::option::Option::Some(name) => {
                        ::std::write!(formatter, "{} {name}", self.code())
                    }
                    ::std::option::Option::None => ::std::write!(formatter, "{}", self.code()),
                }
            }
        }

        impl $crate::__private::serde::Serialize for $name {
            fn serialize<S>(&self, serializer: S) -> ::std::result::Result<S::Ok, S::Error>
            where
                S: $crate::__private::serde::Serializer,
            {
                serializer.serialize_i64(self.code())
            }
        }

        impl<'de> $crate::__private::serde::Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> ::std::result::Result<Self, D::Error>
            where
                D: $crate::__private::serde::Deserializer<'de>,
            {
                struct CodeVisitor;

                impl $crate::__private::serde::de::Visitor<'_> for CodeVisitor {
                    type Value = $name;

                    fn expecting(
                        &self,
                        formatter: &mut ::std::fmt::Formatter<'_>,
                    ) -> ::std::fmt::Result {
                        formatter.write_str("an integer of 64 bits")
                    }

                    fn visit_i64<E>(self, code: i64) -> ::std::result::Result<$name, E>
                    where
                        E: $crate::__private::serde::de::Error,
                    {
                        ::std::result::Result::Ok($name::from(code))
                    }

                    fn visit_u64<E>(self, code: u64) -> ::std::result::Result<$name, E>
                    where
                        E: $crate::__private::serde::de::Error,
                    {
                        match i64::try_from(code) {
                            ::std::result::Result::Ok(code) => {
                                ::std::result::Result::Ok($name::from(code))
                            }
                            ::std::result::Result::Err(_) => ::std::result::Result::Err(
                                E::invalid_value(
                                    $crate::__private::serde::de::Unexpected::Unsigned(code),
                                    &self,
                                ),
                            ),
                        }
                    }
                }

                deserializer.deserialize_i64(CodeVisitor)
            }
        }

        $crate::__code_field_value!($name);
    };
}

/// Not part of the public interface. [`unknown_code_enum!`] implements `ws::FieldValue` with it.
/// The macro runs in the crate that declares the enum, whose features do not say whether this
/// crate has `ws`.
#[cfg(feature = "ws")]
#[doc(hidden)]
#[macro_export]
macro_rules! __code_field_value {
    ($name:ident) => {
        impl $crate::ws::FieldValue for $name {
            fn from_scalar(
                scalar: $crate::ws::Scalar<'_>,
            ) -> ::std::result::Result<::std::option::Option<Self>, $crate::ws::NotReadable> {
                match scalar {
                    $crate::ws::Scalar::Text("") => {
                        ::std::result::Result::Ok(::std::option::Option::None)
                    }
                    $crate::ws::Scalar::Signed(code) => {
                        ::std::result::Result::Ok(::std::option::Option::Some(Self::from(code)))
                    }
                    $crate::ws::Scalar::Unsigned(code) => match i64::try_from(code) {
                        ::std::result::Result::Ok(code) => {
                            ::std::result::Result::Ok(::std::option::Option::Some(Self::from(code)))
                        }
                        ::std::result::Result::Err(_) => {
                            ::std::result::Result::Err($crate::ws::NotReadable)
                        }
                    },
                    _ => ::std::result::Result::Err($crate::ws::NotReadable),
                }
            }
        }
    };
}

/// Not part of the public interface. Without the feature `ws` there is no trait to implement.
#[cfg(not(feature = "ws"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __code_field_value {
    ($name:ident) => {};
}

/// Not part of the public interface. [`unknown_code_enum!`] turns the optional name of a line
/// into the value that its `name` method returns.
#[doc(hidden)]
#[macro_export]
macro_rules! __unknown_code_name {
    () => {
        ::std::option::Option::None
    };
    ($vendor_name:literal) => {
        ::std::option::Option::Some($vendor_name)
    };
}
