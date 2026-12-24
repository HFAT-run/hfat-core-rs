#![cfg_attr(not(doctest), doc = include_str!("../README.md"))]
#![forbid(unsafe_code)]

mod amounts;
mod clock;
#[cfg(any(feature = "hmac", feature = "rsa", feature = "ed25519"))]
mod credentials;
mod endpoint;
mod error;
mod header_names;
pub mod lenient;
#[cfg(any(feature = "hmac", feature = "rsa", feature = "ed25519"))]
mod passphrase;
#[cfg(any(feature = "reqwest", feature = "reqwest-no-provider"))]
mod reqwest_transport;
mod response;
mod transport;
mod unknown_code;
mod unknown_token;
mod with_raw;
#[cfg(feature = "ws")]
pub mod ws;

pub use amounts::{NegativeQuantity, Price, Quantity};
pub use bytes;
pub use clock::{Clock, ClockSync, SyncedClock};
#[cfg(feature = "hmac")]
pub use credentials::sha512_hex;
#[cfg(any(feature = "hmac", feature = "rsa", feature = "ed25519"))]
pub use credentials::{Credentials, KeyError, KeyKind, Signature};
pub use endpoint::{AuthKind, Endpoint};
pub use error::{DecodeError, Error, Outcome, VendorError};
pub use http;
#[cfg(any(feature = "hmac", feature = "rsa", feature = "ed25519"))]
pub use passphrase::Passphrase;
#[cfg(any(feature = "reqwest", feature = "reqwest-no-provider"))]
pub use reqwest_transport::ReqwestTransport;
pub use response::Response;
pub use transport::{BuildRequest, SignError, Transport, TransportError};
pub use with_raw::WithRaw;

/// Not part of the public interface. The macros [`unknown_token_enum!`] and
/// [`unknown_code_enum!`] reach `serde` through this module, so the crate that calls them needs
/// no direct dependency for the macros.
#[doc(hidden)]
pub mod __private {
    pub use serde;
}
