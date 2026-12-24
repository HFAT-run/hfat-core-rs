//! [`Error`], the failure of a WebSocket connection, and [`Close`], the way a server ends one.

use std::error::Error as StdError;
use std::fmt;

use bytes::Bytes;

use super::MessageError;
use crate::header_names::HeaderNames;

/// The failure of a WebSocket connection.
///
/// It is not [`hfat_core::Error`](crate::Error), whose variants describe the answer to one HTTP
/// request. After every variant but [`Error::Message`] the connection is gone, and the program
/// opens a new one.
///
/// `Debug` prints the headers of [`Error::HandshakeRefused`] as their names and its body as its
/// length, because a gateway can set a session cookie there. The fields hold everything.
#[derive(thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A message could not be built. It was not sent, and the connection is as it was.
    #[error(transparent)]
    Message(#[from] MessageError),
    /// No WebSocket connection was made, for example after a failed DNS lookup, TCP connect or TLS
    /// handshake, or because the server did not answer the handshake as WebSocket demands.
    #[error("connecting to the venue failed: {source}")]
    Connect {
        /// The failure of the connector.
        source: Box<dyn StdError + Send + Sync>,
    },
    /// The server answered the handshake with an HTTP status other than 101, for example a refusal
    /// by a rate limit or by a web application firewall.
    #[error("the server refused the WebSocket handshake with HTTP {status}")]
    HandshakeRefused {
        /// The HTTP status.
        status: http::StatusCode,
        /// The headers of the answer. They are boxed so that a `Result` that holds an [`Error`]
        /// stays small.
        headers: Box<http::HeaderMap>,
        /// The body of the answer, or the part of it that the connector read.
        body: Bytes,
    },
    /// The server closed the connection with a close frame.
    #[error("the server closed the connection: {0}")]
    Closed(Close),
    /// The connection ended without a close frame, for example after a reset, or because the
    /// server broke the WebSocket protocol.
    #[error("the connection was lost: {source}")]
    Lost {
        /// The failure of the socket.
        source: Box<dyn StdError + Send + Sync>,
    },
}

impl Error {
    /// A failure before the connection was made.
    ///
    /// The text of `source` reaches the logs of the program, so it must not carry the URL, which
    /// can hold a listen key or a token.
    pub fn connect(source: impl Into<Box<dyn StdError + Send + Sync>>) -> Self {
        Self::Connect {
            source: source.into(),
        }
    }

    /// The end of a connection without a close frame of the server.
    pub fn lost(source: impl Into<Box<dyn StdError + Send + Sync>>) -> Self {
        Self::Lost {
            source: source.into(),
        }
    }

    /// Whether the connection is still there. It is `true` for [`Error::Message`] only.
    #[must_use]
    pub fn is_connection_usable(&self) -> bool {
        matches!(self, Self::Message(_))
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message(error) => formatter.debug_tuple("Message").field(error).finish(),
            Self::Connect { source } => formatter
                .debug_struct("Connect")
                .field("source", source)
                .finish(),
            Self::HandshakeRefused {
                status,
                headers,
                body,
            } => formatter
                .debug_struct("HandshakeRefused")
                .field("status", status)
                .field("headers", &HeaderNames(headers))
                .field("body", &format_args!("<{} bytes>", body.len()))
                .finish(),
            Self::Closed(close) => formatter.debug_tuple("Closed").field(close).finish(),
            Self::Lost { source } => formatter
                .debug_struct("Lost")
                .field("source", source)
                .finish(),
        }
    }
}

/// The content of the close frame of the server.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Close {
    /// The close code. A venue can use codes of its own, which its documentation lists.
    ///
    /// - none: the frame has no code.
    pub code: Option<u16>,
    /// The reason as the server wrote it. It is empty when the frame has none.
    pub reason: String,
}

impl Close {
    /// The content of a close frame.
    #[must_use]
    pub fn new(code: Option<u16>, reason: impl Into<String>) -> Self {
        Self {
            code,
            reason: reason.into(),
        }
    }
}

impl fmt::Display for Close {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.code {
            Some(code) => write!(formatter, "code {code}, reason {:?}", self.reason),
            None => write!(formatter, "no code, reason {:?}", self.reason),
        }
    }
}
