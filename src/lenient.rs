//! `serde` helpers for amounts and whole numbers that venues send as a string in one place and as
//! a number in another.
//!
//! Use them with `#[serde(deserialize_with = "...")]`. An amount is a
//! [`Decimal`](rust_decimal::Decimal) read with [`decimal_from_str_or_number`], and a count, a
//! time or a numeric id is an integer read with [`whole_number_from_str_or_number`]. No helper
//! turns an empty string into zero, because a zero that the venue did not send is
//! indistinguishable from a real zero. A field that the venue can leave out is an `Option` with
//! [`option_decimal_from_str_or_number`] or [`option_whole_number_from_str_or_number`].
//!
//! Some venues write `""` where a field has no value.
//! [`option_decimal_from_str_or_number`] reads it as `None`. For a whole number,
//! [`option_whole_number_from_str_or_number_or_empty`] does, and for an optional value of
//! [`unknown_token_enum!`](crate::unknown_token_enum), [`option_token_from_str_or_empty`] does.
//! For a boolean, [`option_bool_or_empty`] does, and for a boolean that the venue writes as
//! text, [`option_bool_from_str_or_bool_or_empty`].
//!
//! Every helper also reads a number in the form that `serde_json` uses when its
//! `arbitrary_precision` feature is on. Any crate of a program can switch that feature on, so
//! the author of the program need not have chosen it. The details are at
//! [`decimal_from_str_or_number`] and [`whole_number_from_str_or_number`].
//!
//! Two limits on the digits of an amount apply. A [`Decimal`](rust_decimal::Decimal) holds a
//! 96-bit mantissa and at most 28 decimal places. The `Decimal` readers refuse a string whose
//! value it does not hold exactly, and never round a string. A number without quotes that has
//! more than 28 decimal places they round to 28, and they refuse it when a `Decimal` still does
//! not hold it. A bare JSON number that the default `serde_json` parser reads goes through an
//! `f64` and is exact up to about 15 significant digits, unless `arbitrary_precision` is on. A
//! whole number is exact in every build.
//!
//! A field that a venue sends beyond what a [`Decimal`](rust_decimal::Decimal) holds is an
//! [`ExactAmount`], read with [`exact_amount_from_str_or_number`] or
//! [`option_exact_amount_from_str_or_number`]. It keeps the venue's text where no `Decimal` holds
//! the value.
//!
//! A key whose JSON type the venue does not state, and that the caller keeps as an opaque id, is
//! an `Option<String>` read with [`option_text_from_str_or_number`]. It keeps the digits of an
//! integer or the text of a string, and states no type for the value.

mod boolean;
mod decimal;
mod decimal_text;
mod exact_amount;
pub(crate) mod number_token;
mod text;
mod token;
mod whole_number;

pub use boolean::{option_bool_from_str_or_bool_or_empty, option_bool_or_empty};
pub use decimal::{decimal_from_str_or_number, option_decimal_from_str_or_number};
pub use exact_amount::{
    ExactAmount, exact_amount_from_str_or_number, option_exact_amount_from_str_or_number,
};
pub use text::option_text_from_str_or_number;
pub use token::option_token_from_str_or_empty;
pub use whole_number::{
    WholeNumber, option_whole_number_from_str_or_number,
    option_whole_number_from_str_or_number_or_empty, whole_number_from_str_or_number,
};
