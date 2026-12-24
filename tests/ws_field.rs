//! What a `ws::Field` makes of each JSON value, for every type that it can hold.
//!
//! Under the feature `strict-fields` the values that cannot be read fail the message, so the file
//! holds one test for each of the two builds and shares the cases between them.

#![cfg(feature = "ws")]

use hfat_core::lenient::ExactAmount;
use hfat_core::ws::{Field, FieldValue, NotReadable, Scalar, object_as};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde::de::MapAccess;
use serde::de::value::{Error as ValueError, U128Deserializer};

hfat_core::unknown_token_enum! {
    enum Side {
        Buy = "buy",
        Sell = "sell",
    }
}

hfat_core::unknown_token_enum! {
    enum Mode {
        Single = "",
        Dual = "dual",
    }
}

hfat_core::unknown_code_enum! {
    enum Code {
        Invalid = 1,
    }
}

/// A nested object, as a venue crate declares one.
#[derive(Debug, PartialEq, Deserialize)]
struct Fee {
    rate: Field<Decimal>,
    currency: Field<String>,
}

impl FieldValue for Fee {
    fn from_scalar(_: Scalar<'_>) -> Result<Option<Self>, NotReadable> {
        Err(NotReadable)
    }

    fn from_object<'de, A: MapAccess<'de>>(object: A) -> Result<Option<Self>, A::Error> {
        object_as(object)
    }
}

/// A field between two others, so a reader that leaves a part of its value behind breaks `after`.
#[derive(Debug, Deserialize)]
#[serde(bound(deserialize = "T: FieldValue"))]
struct Around<T: FieldValue> {
    before: u64,
    field: Field<T>,
    after: u64,
}

fn read<T: FieldValue>(json: &str) -> Result<Field<T>, serde_json::Error> {
    let message = format!(r#"{{"before":1,"field":{json},"after":2}}"#);
    let around: Around<T> = serde_json::from_str(&message)?;
    assert_eq!((around.before, around.after), (1, 2), "{json}");
    Ok(around.field)
}

/// The form in which `serde_json` hands a number over when its feature `arbitrary_precision` is
/// on. Writing it out runs that path in every build.
fn literal(number: &str) -> String {
    format!(r#"{{"$serde_json::private::Number":"{number}"}}"#)
}

#[track_caller]
fn assert_value<T: FieldValue + PartialEq + std::fmt::Debug>(json: &str, value: T) {
    assert_eq!(read::<T>(json).unwrap(), Field::Value(value), "{json}");
}

#[test]
fn a_value_reads_in_every_form_in_which_a_venue_writes_it() {
    let price = Decimal::new(702_005, 1);
    assert_value(r#""70200.5""#, price);
    assert_value("70200.5", price);
    assert_value(&literal("70200.5"), price);
    assert_value("7", 7_u64);
    assert_value(r#""7""#, 7_u64);
    assert_value("-7", -7_i64);
    assert_value("true", true);
    assert_value(r#""""#, String::new());
    let beyond = "12345678901234567890123456789012";
    let exact = ExactAmount::BeyondDecimal(beyond.to_owned());
    assert_value(&format!(r#""{beyond}""#), exact);

    assert_value(r#""sell""#, Side::Sell);
    assert_value(r#""short""#, Side::Unknown("short".to_owned()));
    assert_value(r#""""#, Mode::Single);
    assert_value("1", Code::Invalid);
    assert_value("-9", Code::Unknown(-9));

    let fee = Fee {
        rate: Field::Value(Decimal::new(5, 4)),
        currency: Field::Value("USDT".to_owned()),
    };
    assert_value(r#"{"rate":"0.0005","currency":"USDT"}"#, fee);
}

#[test]
fn no_value_is_absent_and_never_a_zero() {
    let absent: Around<u64> = serde_json::from_str(r#"{"before":1,"after":2}"#).unwrap();
    assert_eq!(absent.field, Field::Absent);
    assert_eq!(read::<Fee>("null").unwrap(), Field::Absent);

    assert_eq!(read::<Decimal>(r#""""#).unwrap(), Field::Absent);
    assert_eq!(read::<ExactAmount>(r#""""#).unwrap(), Field::Absent);
    assert_eq!(read::<u64>(r#""""#).unwrap(), Field::Absent);
    assert_eq!(read::<i64>(r#""""#).unwrap(), Field::Absent);
    assert_eq!(read::<bool>(r#""""#).unwrap(), Field::Absent);
    assert_eq!(read::<Side>(r#""""#).unwrap(), Field::Absent);
    assert_eq!(read::<Code>(r#""""#).unwrap(), Field::Absent);
}

/// The outcome of a value that is not a `T`, with the text that the field keeps.
#[cfg(not(feature = "strict-fields"))]
#[track_caller]
fn assert_unreadable<T: FieldValue + std::fmt::Debug>(json: &str, text: Option<&str>) {
    match read::<T>(json).unwrap() {
        Field::Unreadable(unreadable) => assert_eq!(unreadable.text.as_deref(), text, "{json}"),
        other => panic!("{json} reads as {other:?}"),
    }
}

#[cfg(feature = "strict-fields")]
#[track_caller]
fn assert_unreadable<T: FieldValue + std::fmt::Debug>(json: &str, _text: Option<&str>) {
    let error = read::<T>(json).unwrap_err().to_string();
    assert!(error.contains("cannot be read as"), "{json}: {error}");
}

/// The neighbours of the field are still read in the default build, which `read` asserts.
#[test]
fn a_value_of_another_type_is_unreadable_or_fails_the_strict_build() {
    assert_unreadable::<Decimal>(r#"{"long":{"max":[1]},"short":2}"#, None);
    assert_unreadable::<Decimal>("{}", None);
    assert_unreadable::<Decimal>("[1,[2],{}]", None);
    assert_unreadable::<Decimal>(r#""ten""#, Some("ten"));
    assert_unreadable::<Decimal>("true", Some("true"));
    assert_unreadable::<u64>("-1", Some("-1"));
    assert_unreadable::<u64>("1.5", Some("1.5"));
    assert_unreadable::<u64>(&literal("1.5"), Some("1.5"));
    assert_unreadable::<bool>("1", Some("1"));
    assert_unreadable::<String>("1", Some("1"));
    assert_unreadable::<Side>("1", Some("1"));
    assert_unreadable::<Code>(r#""1""#, Some("1"));
    assert_unreadable::<Code>("9223372036854775808", Some("9223372036854775808"));
    assert_unreadable::<Fee>(&literal("1.5"), Some("1.5"));
}

/// A program can decode the types with a decoder of its own.
#[test]
fn a_field_reads_through_another_deserializer() {
    let value = serde_json::json!({"before": 1, "field": {"rate": 5}, "after": 2});
    let around: Around<Fee> = serde_json::from_value(value).unwrap();
    let fee = Fee {
        rate: Field::Value(Decimal::from(5)),
        currency: Field::Absent,
    };
    assert_eq!(around.field, Field::Value(fee));

    let beyond_u64 = U128Deserializer::<ValueError>::new(18_446_744_073_709_551_616);
    assert_eq!(
        Field::deserialize(beyond_u64).unwrap(),
        Field::Value(Decimal::from(18_446_744_073_709_551_616_u128))
    );
}
