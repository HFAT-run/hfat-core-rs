//! [`Message`], one whole WebSocket message, and [`MessageError`], the failure to build one.

use std::fmt;

use bytes::Bytes;

use crate::SignError;

/// One whole WebSocket data message, in either direction.
///
/// `Debug` prints the kind and the length, for example `Text(<26 bytes>)`, and never the content,
/// because a login message can hold the API key and the passphrase, and an account message can hold
/// a balance.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Message {
    /// A text message. The bytes are UTF-8, as [`Message::text`] builds them. The default connector
    /// refuses to send other bytes with [`MessageError::NotUtf8`].
    Text(Bytes),
    /// A binary message.
    Binary(Bytes),
}

impl Message {
    /// A text message.
    #[must_use]
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(Bytes::from(text.into()))
    }

    /// The content of the message.
    #[must_use]
    pub fn as_bytes(&self) -> &Bytes {
        match self {
            Self::Text(bytes) | Self::Binary(bytes) => bytes,
        }
    }
}

impl fmt::Debug for Message {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self {
            Self::Text(_) => "Text",
            Self::Binary(_) => "Binary",
        };
        write!(formatter, "{kind}(<{} bytes>)", self.as_bytes().len())
    }
}

/// An outbound message could not be built. It was not sent, and the connection is as it was.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum MessageError {
    /// The message could not be signed.
    #[error(transparent)]
    Sign(SignError),
    /// A part of the message exceeds a limit that the venue documents.
    #[error("`{field}` is {actual}, but the venue allows at most {limit}, so nothing was sent")]
    Limit {
        /// The name of the part, in the venue's words.
        field: &'static str,
        /// The largest size that the venue accepts, in the unit of the documentation of the part.
        limit: usize,
        /// The size that the caller passed, in the same unit.
        actual: usize,
    },
    /// The bytes of a [`Message::Text`] are not UTF-8.
    #[error("the bytes of the text message are not UTF-8, so it was not sent")]
    NotUtf8,
}

impl From<SignError> for MessageError {
    fn from(error: SignError) -> Self {
        Self::Sign(error)
    }
}
