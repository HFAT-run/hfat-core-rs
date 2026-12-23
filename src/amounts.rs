//! The two amounts of an order request that have a type of their own: the quantity and the price.

use std::fmt;

use rust_decimal::Decimal;

#[cfg(test)]
mod tests;

/// The quantity of an order: how much the order buys or sells.
///
/// The unit is the unit of the route that takes it, for example the base asset or a count of
/// contracts, and the venue crate that takes a `Quantity` says which.
///
/// A request takes the quantity and the [`Price`] as two types, so a call that passes them in the
/// wrong order does not compile. A [`Decimal`] is not accepted in their place, and there is no
/// conversion from one, because `.into()` would take the wrong variable without a word. Wrap the
/// value with [`new`](Self::new), where the name of the variable shows at the call.
///
/// A quantity is never negative. The side of the order gives its direction, and a venue that has no
/// side parameter writes the side as the sign of the amount, so a negative quantity there would
/// reverse the order. [`new`](Self::new) therefore returns [`NegativeQuantity`] for a value with a
/// minus sign, `-0` included, because a request would write that sign. Zero is accepted, because a
/// venue can give a zero amount a meaning, for example the displayed part of an iceberg order, and
/// the venue decides whether a route takes it.
///
/// The value keeps the scale it was built with, and a request writes it the same way, so a quantity
/// built from `Decimal::new(10, 1)` is sent as `1.0`. The type does not check the value against the
/// limits of the venue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Quantity(Decimal);

impl Quantity {
    /// The quantity `quantity`.
    ///
    /// # Errors
    ///
    /// [`NegativeQuantity`] when `quantity` has a minus sign, `-0` included. The error carries the
    /// value.
    ///
    /// # Examples
    ///
    /// ```
    /// use hfat_core::Quantity;
    /// use rust_decimal::Decimal;
    ///
    /// let quantity = Quantity::new(Decimal::new(15, 1))?;
    /// assert_eq!(quantity.to_string(), "1.5");
    ///
    /// let refused = Quantity::new(Decimal::new(-15, 1)).unwrap_err();
    /// assert_eq!(refused.value(), Decimal::new(-15, 1));
    /// # Ok::<(), hfat_core::NegativeQuantity>(())
    /// ```
    pub const fn new(quantity: Decimal) -> Result<Self, NegativeQuantity> {
        if quantity.is_sign_negative() {
            Err(NegativeQuantity { value: quantity })
        } else {
            Ok(Self(quantity))
        }
    }

    /// The value as a [`Decimal`].
    #[must_use]
    pub const fn get(self) -> Decimal {
        self.0
    }
}

impl fmt::Display for Quantity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, formatter)
    }
}

/// The error of [`Quantity::new`]: the value has a minus sign, and a quantity is never negative.
///
/// It is returned before any request exists, so nothing was sent. Give the direction with the side
/// of the order and the amount as a value without a sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the quantity {value} is negative, and the side of an order gives its direction")]
pub struct NegativeQuantity {
    value: Decimal,
}

impl NegativeQuantity {
    /// The value that [`Quantity::new`] refused.
    #[must_use]
    pub const fn value(self) -> Decimal {
        self.value
    }
}

/// The price of an order: the limit price of the order.
///
/// The unit is the unit of the route that takes it, for example the quote asset or the quote
/// currency of a contract, and the venue crate that takes a `Price` says which. A trigger price,
/// which starts a conditional order, is not a `Price` unless the venue crate says so.
///
/// A request takes the [`Quantity`] and the price as two types, so a call that passes them in the
/// wrong order does not compile. A [`Decimal`] is not accepted in their place, and there is no
/// conversion from one, because `.into()` would take the wrong variable without a word. Wrap the
/// value with [`new`](Self::new), where the name of the variable shows at the call.
///
/// The value keeps the scale it was built with, and a request writes it the same way. The type does
/// not check the value against the limits of the venue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Price(Decimal);

impl Price {
    /// The price `price`.
    #[must_use]
    pub const fn new(price: Decimal) -> Self {
        Self(price)
    }

    /// The value as a [`Decimal`].
    #[must_use]
    pub const fn get(self) -> Decimal {
        self.0
    }
}

impl fmt::Display for Price {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, formatter)
    }
}
