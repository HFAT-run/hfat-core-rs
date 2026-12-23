//! The reader of a boolean that a venue writes as text: the values that no order fixture of a
//! venue crate carries.

use hfat_core::lenient::option_bool_from_str_or_bool_or_empty;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Optional {
    #[serde(default, deserialize_with = "option_bool_from_str_or_bool_or_empty")]
    value: Option<bool>,
}

fn optional(json: &str) -> Result<Option<bool>, serde_json::Error> {
    serde_json::from_str::<Optional>(json).map(|parsed| parsed.value)
}

#[test]
fn an_empty_text_is_none_and_any_other_text_is_an_error() {
    assert_eq!(optional(r#"{"value": ""}"#).unwrap(), None);
    for text in ["TRUE", "1", "yes"] {
        assert!(optional(&format!(r#"{{"value": "{text}"}}"#)).is_err());
    }
}
