//! [`Socket`] and [`Connector`], the contract between a [`Connection`](super::Connection) and the
//! WebSocket library below it.

use std::future::Future;

use super::{Error, Message};

/// An open WebSocket that carries whole messages.
///
/// The implementation joins the fragments of a message, undoes a compression that it agreed on in
/// the handshake, answers a ping frame of the server and answers its close frame. None of them
/// reaches the caller as a message.
///
/// After the end of the connection every call fails with that end again: with [`Error::Closed`]
/// when the server sent a close frame, and with [`Error::Lost`] otherwise.
pub trait Socket: Send {
    /// The next data message.
    ///
    /// It is cancel safe: a message that arrived in part when the future was dropped is still
    /// there for the next call.
    ///
    /// # Errors
    ///
    /// - [`Error::Closed`]: the server sent a close frame.
    /// - [`Error::Lost`]: the connection ended without one.
    fn receive(&mut self) -> impl Future<Output = Result<Message, Error>> + Send;

    /// Sends one message and waits until it left the buffers of the program.
    ///
    /// It is not cancel safe: when the future is dropped, the message can be sent in full, later
    /// or never.
    ///
    /// # Errors
    ///
    /// - [`Error::Message`]: the message cannot be sent as a WebSocket message. The connection is
    ///   as it was.
    /// - [`Error::Closed`]: [`receive`](Self::receive) already returned the close frame.
    /// - [`Error::Lost`]: the connection broke. A close frame that arrived before is not read
    ///   here, and [`receive`](Self::receive) returns it after the messages that came first.
    fn send(&mut self, message: Message) -> impl Future<Output = Result<(), Error>> + Send;

    /// Sends a close frame. It does not wait for the answer of the server.
    ///
    /// # Errors
    ///
    /// The connection had ended already, or it broke before the frame left.
    fn close(&mut self) -> impl Future<Output = Result<(), Error>> + Send;
}

/// Opens a [`Socket`].
///
/// A program implements it to choose its own WebSocket library, proxy, TLS settings or network
/// interface.
pub trait Connector: Send + Sync {
    /// The socket that it opens.
    type Socket: Socket;

    /// Connects to the address of `request` and completes the WebSocket handshake with its
    /// headers.
    ///
    /// The request holds only the headers of the venue. The implementation adds those of the
    /// handshake itself (`Host`, `Connection`, `Upgrade` and `Sec-WebSocket-*`). The address can
    /// hold a listen key or a token, so an error text must not carry it.
    ///
    /// # Errors
    ///
    /// - [`Error::HandshakeRefused`]: the server answered with an HTTP status other than 101.
    /// - [`Error::Connect`]: every other failure.
    fn connect(
        &self,
        request: http::Request<()>,
    ) -> impl Future<Output = Result<Self::Socket, Error>> + Send;
}
