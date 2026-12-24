//! [`Event`], what one inbound message says, and [`Vocabulary`], the types that one venue puts
//! into it.

use std::fmt::Debug;

use super::Message;
use crate::DecodeError;

/// The types that one venue puts into the variants of [`Event`].
///
/// A venue that documents no message of a kind uses [`Infallible`](std::convert::Infallible) for
/// it, and then no value of that variant exists.
pub trait Vocabulary: Debug {
    /// The data of every channel, usually an enum with one variant per channel.
    type Data: Debug + Send;
    /// The answer to a subscription or to its end.
    type Acknowledgement: Debug + Send;
    /// The answer to a login of the connection.
    type LoggedIn: Debug + Send;
    /// The refusal of a request.
    type Refusal: Debug + Send;
    /// The end of a subscription that the venue decided.
    type SubscriptionEnd: Debug + Send;
    /// A message about the service or the connection.
    type Notice: Debug + Send;
}

/// What one inbound message says.
///
/// No variant ends the connection. The end of a connection is an [`Error`](super::Error).
#[derive(Debug)]
#[non_exhaustive]
pub enum Event<V: Vocabulary> {
    /// Data of a channel. It can arrive before the acknowledgement of its subscription.
    Data(V::Data),
    /// The venue accepted a subscription. It can still end it later, with
    /// [`Event::SubscriptionEnded`].
    Subscribed(V::Acknowledgement),
    /// The venue accepted the end of a subscription.
    Unsubscribed(V::Acknowledgement),
    /// The venue accepted the login of the connection.
    LoggedIn(V::LoggedIn),
    /// The venue refused a request. The connection stays open.
    Refused(V::Refusal),
    /// The venue ended a subscription that it had accepted. The connection stays open.
    SubscriptionEnded(V::SubscriptionEnd),
    /// The answer to a ping that the program sent as a message.
    Pong,
    /// A message about the service or the connection. The connection stays open.
    Notice(V::Notice),
    /// A message of a channel or a kind that this release does not model, as it arrived.
    Unknown(Message),
    /// A message of a kind that this release models, whose content could not be read.
    Undecodable(Undecodable),
}

/// A message that could not be read, with the reason.
#[derive(Debug)]
#[non_exhaustive]
pub struct Undecodable {
    /// The message as it arrived.
    pub message: Message,
    /// The channel in the venue's words.
    ///
    /// - none: the part of the message that names the channel could not be read either.
    pub channel: Option<String>,
    /// Why the message could not be read.
    pub source: DecodeError,
}

impl Undecodable {
    /// A message that could not be read. For the venue crates.
    pub fn new(message: Message, channel: Option<String>, source: impl Into<DecodeError>) -> Self {
        Self {
            message,
            channel,
            source: source.into(),
        }
    }
}
