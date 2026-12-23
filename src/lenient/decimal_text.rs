//! Reads the text of a decimal into a [`Decimal`] only when the [`Decimal`] holds the same value.
//!
//! `Decimal::from_str` rounds a text with more than 28 decimal places or 29 significant digits,
//! silently and without an error, and `Decimal::from_str_exact` refuses the exponent form. So the
//! reader parses with `from_str` and then compares the value of the text with the value of the
//! result, digit by digit. A literal of at most 28 digits with no exponent skips the comparison,
//! because every such value fits a [`Decimal`]. Every reader of an amount in the `lenient` module
//! reads text through [`read_decimal_text`]. The [`Decimal`] readers read a number that the venue
//! sent without quotes through [`read_number_literal`], which can round it.

use std::ops::Range;
use std::str::FromStr;

use rust_decimal::Decimal;

const DIGITS_THAT_ALWAYS_FIT: usize = 28;

const MOST_PLACES: i64 = 28;

const MOST_INTEGER_DIGITS: i64 = 29;

/// What the text of an amount holds.
pub(super) enum DecimalReading {
    /// A [`Decimal`] with exactly the value of the text. Its scale can be smaller than the number
    /// of decimal places of the text when the text ends in zeros past the 28th place.
    Exact(Decimal),
    /// A decimal literal whose value no [`Decimal`] holds: its magnitude exceeds `Decimal::MAX`,
    /// or it has a digit that a [`Decimal`] would round off. A literal with an exponent is also
    /// here when its mantissa alone does not fit a [`Decimal`], whatever the exponent makes of it.
    BeyondDecimal,
    /// Not a decimal, with the error of `rust_decimal`.
    NotDecimal(rust_decimal::Error),
}

/// Reads `text` as a decimal and says whether a [`Decimal`] holds its value exactly.
///
/// A literal is an optional sign, digits with an optional decimal point (`5`, `5.`, `.5`, `0.5`)
/// and an optional exponent (`3.825e-9`). Any other text that `rust_decimal` reads, such as
/// `1_000`, is read with `Decimal::from_str_exact`, which refuses to round.
pub(super) fn read_decimal_text(text: &str) -> DecimalReading {
    let Some(literal) = decimal_literal(text) else {
        return match Decimal::from_str_exact(text) {
            Ok(decimal) => DecimalReading::Exact(decimal),
            Err(error) => DecimalReading::NotDecimal(error),
        };
    };
    let always_fits = !literal.has_exponent && literal.digits <= DIGITS_THAT_ALWAYS_FIT;
    match Decimal::from_str(text) {
        Ok(decimal) if always_fits || same_value(text, &decimal.to_string()) => {
            DecimalReading::Exact(decimal)
        }
        Ok(_) | Err(_) => DecimalReading::BeyondDecimal,
    }
}

/// Reads the literal of a number that the venue sent without quotes.
///
/// A literal whose value a [`Decimal`] holds reads as in [`read_decimal_text`]. Any other literal
/// is rounded to 28 decimal places, half away from zero. It is [`DecimalReading::BeyondDecimal`]
/// when no [`Decimal`] holds the rounded value either.
pub(super) fn read_number_literal(literal: &str) -> DecimalReading {
    match read_decimal_text(literal) {
        DecimalReading::BeyondDecimal => rounded_to_most_places(literal)
            .map_or(DecimalReading::BeyondDecimal, |rounded| {
                read_decimal_text(&rounded)
            }),
        reading => reading,
    }
}

fn rounded_to_most_places(literal: &str) -> Option<String> {
    let Significand {
        negative,
        digits,
        exponent,
    } = significand(literal)?;
    let point = exponent.checked_add(i64::try_from(digits.len()).ok()?)?;
    if point > MOST_INTEGER_DIGITS {
        return None;
    }
    let digit = |index: i64| {
        usize::try_from(index)
            .ok()
            .and_then(|index| digits.as_bytes().get(index))
            .map_or(0, |byte| u128::from(byte - b'0'))
    };
    let number = |indexes: Range<i64>| indexes.fold(0, |number, index| number * 10 + digit(index));
    let end = point + MOST_PLACES;
    let rounded_fraction = number(point..end) + u128::from(digit(end) >= 5);
    let one = 10_u128.pow(Decimal::MAX_SCALE);
    let integer = number(0..point) + rounded_fraction / one;
    let fraction = rounded_fraction % one;
    let sign = if negative { "-" } else { "" };
    Some(format!("{sign}{integer}.{fraction:028}"))
}

struct DecimalLiteral {
    digits: usize,
    has_exponent: bool,
}

fn decimal_literal(text: &str) -> Option<DecimalLiteral> {
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    let mut digits = 0;
    let mut has_point = false;
    let mut exponent = None;
    for (index, byte) in unsigned.bytes().enumerate() {
        match byte {
            b'0'..=b'9' => digits += 1,
            b'.' if !has_point => has_point = true,
            b'e' | b'E' => {
                exponent = Some(&unsigned[index + 1..]);
                break;
            }
            _ => return None,
        }
    }
    (digits > 0 && exponent.is_none_or(is_exponent)).then_some(DecimalLiteral {
        digits,
        has_exponent: exponent.is_some(),
    })
}

fn is_exponent(text: &str) -> bool {
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

fn same_value(text: &str, decimal_text: &str) -> bool {
    match (significand(text), significand(decimal_text)) {
        (Some(left), Some(right)) => left == right,
        _ => false,
    }
}

#[derive(PartialEq, Eq)]
struct Significand {
    negative: bool,
    digits: String,
    exponent: i64,
}

fn significand(text: &str) -> Option<Significand> {
    let negative = text.starts_with('-');
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    let (mantissa, exponent) = match unsigned.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, exponent.parse::<i64>().ok()?),
        None => (unsigned, 0),
    };
    let (integer, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let all_digits = format!("{integer}{fraction}");
    let without_leading = all_digits.trim_start_matches('0');
    let digits = without_leading.trim_end_matches('0');
    if digits.is_empty() {
        return Some(Significand {
            negative: false,
            digits: String::new(),
            exponent: 0,
        });
    }
    let trailing_zeros = i64::try_from(without_leading.len() - digits.len()).ok()?;
    let fraction_places = i64::try_from(fraction.len()).ok()?;
    Some(Significand {
        negative,
        digits: digits.to_owned(),
        exponent: exponent
            .checked_sub(fraction_places)?
            .checked_add(trailing_zeros)?,
    })
}
