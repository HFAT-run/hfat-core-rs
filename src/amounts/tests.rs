use rust_decimal::Decimal;

use super::{NegativeQuantity, Quantity};

/// catches: a check written as `quantity < Decimal::ZERO`, which admits `-0` because `-0` equals
/// `0`, while a request writes it as `-0`.
#[test]
fn a_value_with_a_minus_sign_is_refused_with_the_value_and_negative_zero_too() {
    let mut negative_zero = Decimal::ZERO;
    negative_zero.set_sign_negative(true);

    assert_eq!(
        Quantity::new(Decimal::new(-1, 3)).map_err(NegativeQuantity::value),
        Err(Decimal::new(-1, 3))
    );
    assert_eq!(
        Quantity::new(negative_zero).map_err(NegativeQuantity::value),
        Err(negative_zero)
    );
}

/// catches: a check that also refuses zero, which a venue can take as a value with a meaning.
#[test]
fn zero_is_accepted() {
    assert_eq!(
        Quantity::new(Decimal::ZERO).map(Quantity::get),
        Ok(Decimal::ZERO)
    );
}
