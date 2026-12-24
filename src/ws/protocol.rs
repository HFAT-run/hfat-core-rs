//! [`Protocol`], the messages of one venue without a socket.

use std::time::Duration;

use super::{Event, Message, MessageError, Vocabulary};

/// The WebSocket protocol of one venue: it builds the outbound messages and reads the inbound ones.
///
/// It owns no socket and keeps no state of a connection, so a program with its own socket uses it
/// alone, and one value serves any number of connections one after another.
///
/// Build a message when you send it and not earlier, because a message can carry a time and a
/// signature over that time, and the venue refuses an old one.
pub trait Protocol: Send + Sync {
    /// The types of the events of the venue.
    type Vocabulary: Vocabulary;
    /// What one subscription names, for example a channel and an instrument.
    type Subscription: Send + Sync;

    /// The address and the headers of the venue.
    ///
    /// Send every header, because one can change what the venue sends. The headers of the WebSocket
    /// handshake itself (`Host`, `Connection`, `Upgrade` and `Sec-WebSocket-*`) are not in the
    /// request, and the WebSocket library adds them.
    ///
    /// # Errors
    ///
    /// The request could not be built, for example from a base URL that is not a URL.
    fn handshake(&self) -> Result<http::Request<()>, MessageError>;

    /// The messages that subscribe, to be sent in this order.
    ///
    /// Whether one message holds one subscription or all of them is the venue's rule.
    ///
    /// # Errors
    ///
    /// One of the messages could not be built. No message is returned then.
    fn subscribe(&self, subscriptions: &[Self::Subscription])
    -> Result<Vec<Message>, MessageError>;

    /// The messages that end subscriptions, to be sent in this order.
    ///
    /// # Errors
    ///
    /// One of the messages could not be built. No message is returned then.
    fn unsubscribe(
        &self,
        subscriptions: &[Self::Subscription],
    ) -> Result<Vec<Message>, MessageError>;

    /// The ping that the venue reads as a message and answers with [`Event::Pong`]. It is not the
    /// ping frame of WebSocket.
    ///
    /// # Errors
    ///
    /// The message could not be built.
    fn ping(&self) -> Result<Message, MessageError>;

    /// The time after which the venue closes a connection that carried no message.
    ///
    /// - none: the venue publishes no such time.
    fn idle_limit(&self) -> Option<Duration>;

    /// Reads one inbound message.
    ///
    /// It does not fail: a message that cannot be read is [`Event::Undecodable`], and one of an
    /// unknown kind is [`Event::Unknown`].
    fn decode(&self, message: &Message) -> Event<Self::Vocabulary>;
}

/// A venue that has one login for the whole connection.
///
/// A venue that signs each private subscription instead does not implement it.
pub trait Login: Protocol {
    /// The message that logs the connection in. The venue answers with [`Event::LoggedIn`] or
    /// [`Event::Refused`].
    ///
    /// # Errors
    ///
    /// The message could not be built or signed.
    fn login(&self) -> Result<Message, MessageError>;
}
