//! An enum declared with `unknown_code_enum!` keeps a number it does not know, and writes back
//! exactly what it read. The macro is expanded here, in a crate that is not `hfat-core`, as a
//! venue crate expands it.

use serde_json::error::Category;

hfat_core::unknown_code_enum! {
    /// The state of an order.
    enum OrderState {
        /// The order failed.
        Failed = -1000,
        /// The order rests on the book.
        Open = 1,
    }
}

#[test]
fn a_number_reads_as_its_variant_and_is_written_back_exactly_as_it_was_read() {
    let cases = [
        ("-1000", OrderState::Failed),
        ("1", OrderState::Open),
        ("7", OrderState::Unknown(7)),
        ("-5", OrderState::Unknown(-5)),
    ];
    for (text, expected) in cases {
        let state: OrderState = serde_json::from_str(text).unwrap();

        assert_eq!(state, expected, "{text}");
        assert_eq!(serde_json::to_string(&state).unwrap(), text);
        assert_eq!(state.to_string(), text);
    }
}

#[test]
fn an_integer_beyond_the_range_of_i64_fails_instead_of_wrapping() {
    let error = serde_json::from_str::<OrderState>("9223372036854775808").unwrap_err();

    assert_eq!(error.classify(), Category::Data);
}
