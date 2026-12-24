//! WebSocket, behind the feature `ws`: the messages, the events, the order book check and the
//! connection that every venue crate shares.
//!
//! - [`Protocol`] builds the messages of one venue and reads its messages into [`Event`]s. A venue
//!   crate implements it.
//! - [`Field`] and [`Batch`] keep one value that cannot be read from failing the message that
//!   carries it.
//! - [`ContinuityCheck`] says whether a change of an order book follows the last one. It holds no
//!   book.
//! - [`Connection`] sends the messages of a [`Protocol`] through a [`Socket`] and returns its
//!   events. It does nothing by itself: no reconnect, no ping and no order book.
//! - [`Connector`] opens the [`Socket`]. The feature `ws-tungstenite` holds a default one, and a
//!   program can bring its own. No type of a WebSocket library is in a public signature.
//! - [`Error`] is the failure of a connection. It is a type of its own and never becomes an
//!   [`hfat_core::Error`](crate::Error).
//!
//! # Reading a message with another decoder
//!
//! The types of a venue crate implement `serde::Deserialize` for any self-describing decoder, so a
//! program with a JSON decoder of its own can read a message without [`Protocol::decode`].

mod batch;
mod connection;
mod continuity;
mod error;
mod event;
mod field;
mod field_value;
mod message;
mod protocol;
mod socket;
#[cfg(feature = "ws-tungstenite-no-provider")]
mod tungstenite;

#[doc(hidden)]
pub use batch::batch_from_json;
pub use batch::{Batch, UndecodableElement};
pub use connection::Connection;
pub use continuity::{Continuity, ContinuityCheck, SequenceId, SequenceLink};
pub use error::{Close, Error};
pub use event::{Event, Undecodable, Vocabulary};
pub use field::{Field, UnreadableField};
#[doc(hidden)]
pub use field_value::object_as;
pub use field_value::{FieldValue, NotReadable, Scalar};
pub use message::{Message, MessageError};
pub use protocol::{Login, Protocol};
pub use socket::{Connector, Socket};
#[cfg(feature = "ws-tungstenite-no-provider")]
pub use tungstenite::{TungsteniteConnector, TungsteniteSocket};
