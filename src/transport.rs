//! The contract between a venue client and the code that sends its HTTP requests.
//!
//! A venue client describes the call with an [`Endpoint`] and a closure that builds the signed
//! request. A [`Transport`] sends it. The boundary types are those of the `http` crate, so no
//! HTTP client library appears in a public signature.

use std::error::Error as StdError;
use std::future::Future;

use bytes::Bytes;

use crate::Endpoint;

/// The closure that builds and signs one request.
///
/// A [`Transport`] calls it once per attempt, and never reuses a request that an earlier
/// call returned. The closure reads the clock each time it runs, so every attempt carries a
/// fresh timestamp and a fresh signature.
pub type BuildRequest<'closure> =
    dyn Fn() -> Result<http::Request<Bytes>, SignError> + Send + Sync + 'closure;

/// Sends the requests of a venue client.
///
/// `I` is the venue crate's endpoint id, the enum that [`Endpoint`] carries. A transport that
/// serves one venue implements `Transport<EndpointId>` and matches the id exhaustively. A
/// transport that serves every venue, such as a plain HTTP sender, implements `Transport<I>`
/// for every `I`.
///
/// The simplest implementation calls `build` once and sends the result. A middleware that
/// retries, for example after a rate-limit answer or a clock correction, calls `build` again
/// for every attempt. A venue rejects a request that carries an old timestamp, so a retry
/// that sends the first request again fails.
///
/// The returned future is `Send`, so a call can run on a multi-threaded runtime. The trait
/// is not object safe, and a venue client is generic over it.
///
/// # Examples
///
/// A transport for a venue with two endpoints. The `match` has no wildcard arm, so adding an
/// endpoint to the venue crate stops this code from compiling until it decides what the new
/// endpoint costs the rate limiter:
///
/// ```
/// use hfat_core::bytes::Bytes;
/// use hfat_core::http;
/// use hfat_core::{BuildRequest, Endpoint, Transport, TransportError};
///
/// enum EndpointId {
///     Ping,
///     NewOrder,
/// }
///
/// struct RateLimitedTransport;
///
/// impl Transport<EndpointId> for RateLimitedTransport {
///     async fn send(
///         &self,
///         endpoint: &Endpoint<EndpointId>,
///         build: &BuildRequest<'_>,
///     ) -> Result<http::Response<Bytes>, TransportError> {
///         let cost = match endpoint.id {
///             EndpointId::Ping => 1,
///             EndpointId::NewOrder => 4,
///         };
///         let request = build()?;
///         // Take `cost` from the rate limiter and hand `request` to an HTTP client here.
///         # let _ = (cost, request);
///         Ok(http::Response::new(Bytes::new()))
///     }
/// }
/// ```
pub trait Transport<I: Send + Sync>: Send + Sync {
    /// Sends the request that `build` produces and returns the venue's answer.
    ///
    /// Any HTTP status is a successful send. The transport returns an error only when no
    /// answer came back or the request could not be built.
    ///
    /// # Errors
    ///
    /// - [`TransportError::Build`]: `build` failed. The attempt that called it sent nothing.
    ///   A middleware that already sent an earlier attempt returns the result of that
    ///   attempt instead, because the earlier request may have reached the venue.
    /// - [`TransportError::Connect`]: no connection was made, so nothing was sent.
    /// - [`TransportError::AfterSend`]: the failure came after the request may have left, so
    ///   the venue may have executed it.
    fn send(
        &self,
        endpoint: &Endpoint<I>,
        build: &BuildRequest<'_>,
    ) -> impl Future<Output = Result<http::Response<Bytes>, TransportError>> + Send;
}

/// A request could not be built or signed.
#[derive(Debug, thiserror::Error)]
#[error("the request could not be built or signed: {source}")]
pub struct SignError {
    source: Box<dyn StdError + Send + Sync>,
}

impl SignError {
    /// Wraps the cause. A `&str` or a `String` also converts, for a failure with no error
    /// type of its own.
    pub fn new(source: impl Into<Box<dyn StdError + Send + Sync>>) -> Self {
        Self {
            source: source.into(),
        }
    }
}

/// A [`Transport`] could not return an answer.
///
/// The variant says how far the request got, because that decides whether sending it again
/// is safe. [`Error::outcome`](crate::Error::outcome) reads it.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum TransportError {
    /// The closure that builds the request failed. Nothing was sent by this attempt.
    #[error(transparent)]
    Build(SignError),
    /// No connection to the venue was made, for example a failed DNS lookup, TCP connect or
    /// TLS handshake. Nothing was sent.
    #[error("connecting to the venue failed, so the request was not sent: {source}")]
    Connect {
        /// The failure of the HTTP client.
        source: Box<dyn StdError + Send + Sync>,
    },
    /// The failure came after the request may have been sent, for example a timeout while
    /// waiting for the answer, a reset connection or an unreadable body. The venue may have
    /// executed the request. A transport that cannot tell which case it has uses this one.
    #[error("the connection failed after the request may have been sent: {source}")]
    AfterSend {
        /// The failure of the HTTP client.
        source: Box<dyn StdError + Send + Sync>,
    },
}

impl TransportError {
    /// A failure before any connection was made. Nothing was sent.
    ///
    /// The text of `source` reaches the logs of the program, so it must not carry the query of
    /// the request, which can hold the signature and the API key.
    pub fn connect(source: impl Into<Box<dyn StdError + Send + Sync>>) -> Self {
        Self::Connect {
            source: source.into(),
        }
    }

    /// A failure after the request may have been sent.
    ///
    /// The text of `source` reaches the logs of the program, so it must not carry the query of
    /// the request, which can hold the signature and the API key.
    pub fn after_send(source: impl Into<Box<dyn StdError + Send + Sync>>) -> Self {
        Self::AfterSend {
            source: source.into(),
        }
    }
}

impl From<SignError> for TransportError {
    fn from(error: SignError) -> Self {
        Self::Build(error)
    }
}
