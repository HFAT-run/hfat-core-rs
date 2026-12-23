use rust_decimal::Decimal;
use serde::Deserialize;

use super::WithRaw;
use crate::lenient::{decimal_from_str_or_number, whole_number_from_str_or_number};

#[derive(Debug, PartialEq, Eq, Deserialize)]
struct Row {
    #[serde(deserialize_with = "whole_number_from_str_or_number")]
    id: u64,
    #[serde(deserialize_with = "decimal_from_str_or_number")]
    price: Decimal,
}

#[derive(Deserialize)]
struct Envelope {
    data: Vec<WithRaw<Row>>,
}

/// catches: a raw text rendered from a parsed value instead of sliced from the body. The spacing,
/// the key order and the number text of each element differ from any rendering by `serde_json`.
#[test]
fn each_element_under_an_envelope_keeps_the_exact_bytes_of_the_body() {
    const FIRST: &str = r#"{"price": 100.50 ,  "id":"7"}"#;
    const SECOND: &str = r#"{ "id" : 8, "price":"0.000000000000000000000001"}"#;
    let body = format!(
        "{{\"success\" :true,\"code\":0,\n \"data\":[ {FIRST},\n{SECOND} ],\"timestamp\":1}}"
    );

    let envelope: Envelope = serde_json::from_slice(body.as_bytes()).unwrap();

    let raws: Vec<&str> = envelope.data.iter().map(WithRaw::raw).collect();
    assert_eq!(raws, [FIRST, SECOND]);
    for raw in raws {
        assert!(body.contains(raw), "{raw} is not a slice of the body");
    }
    let values: Vec<&Row> = envelope.data.iter().map(WithRaw::value).collect();
    assert_eq!(
        values,
        [
            &Row {
                id: 7,
                price: Decimal::new(10_050, 2),
            },
            &Row {
                id: 8,
                price: Decimal::new(1, 24),
            },
        ]
    );
}

/// catches: an owned `RawValue` in place of the borrowed one, which a `serde_json::Value` fills
/// with a text that it renders itself.
#[test]
fn a_decode_through_a_json_value_is_refused() {
    let value: serde_json::Value = serde_json::from_str(r#"[{"id": 1, "price": "2"}]"#).unwrap();

    let decoded = serde_json::from_value::<Vec<WithRaw<Row>>>(value);

    assert!(decoded.is_err(), "decoded through a Value: {decoded:?}");
}

/// catches: a `Debug` that prints the text, which can hold a key that the type does not model.
#[test]
fn debug_prints_the_length_of_the_text_and_not_the_text() {
    let element: WithRaw<Row> =
        serde_json::from_str(r#"{"id":1,"price":"2","api_key":"secret-key"}"#).unwrap();

    let printed = format!("{element:?}");

    assert!(!printed.contains("secret-key"), "{printed}");
    assert!(printed.contains("<43 bytes>"), "{printed}");
}
