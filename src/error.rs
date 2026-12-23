//! The error type that every venue client returns, and what it says about the fate of the
//! request.
//!
//! A venue crate supplies the type of its own error body and its rate-limit type, and exports
//! an alias such as `type Error = hfat_core::Error<ApiError, RateLimits>`. So every venue
//! client has the same error shape, and code written once works with all of them.

use std::error::Error as StdError;
use std::fmt;

use bytes::Bytes;
use http::{HeaderMap, StatusCode};

use crate::header_names::HeaderNames;
use crate::{SignError, TransportError};

mod decode_error;

pub use decode_error::DecodeError;

/// What is known about the fate of a request after it failed.
///
/// The client acts on nothing. The user decides, for example whether to send an order again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Outcome {
    /// The request never left the client, so sending it again is safe.
    NotSent,
    /// The venue read the request and refused it, so it changed nothing.
    Rejected,
    /// The venue may have executed the request. Check its state on the venue before sending
    /// the request again.
    Unknown,
    /// The venue accepted the request, but its answer could not be read. The request has
    /// probably been executed, and the raw answer is kept in the error.
    SucceededUnreadable,
}

/// The error body of one venue, as the venue's own error type implements it.
///
/// The client cannot tell what a venue's error codes mean, so the venue crate states it here.
///
/// # Examples
///
/// ```
/// use hfat_core::{Error, Outcome, VendorError};
/// use http::StatusCode;
///
/// #[derive(Debug, thiserror::Error)]
/// #[error("code {code}: {message}")]
/// struct ApiError {
///     code: i64,
///     message: String,
/// }
///
/// impl VendorError for ApiError {
///     fn outcome(&self, _status: StatusCode) -> Outcome {
///         match self.code {
///             // The venue documents that it may have executed the request.
///             1001 => Outcome::Unknown,
///             _ => Outcome::Rejected,
///         }
///     }
///
///     fn hint(&self) -> Option<&str> {
///         (self.code == 1002).then_some("The local clock is ahead of the venue clock.")
///     }
/// }
///
/// let error: Error<ApiError, ()> = Error::Api {
///     status: StatusCode::BAD_REQUEST,
///     error: ApiError { code: 1002, message: "timestamp ahead".into() },
///     rate_limits: Box::new(()),
/// };
/// assert_eq!(error.outcome(), Outcome::Rejected);
/// assert_eq!(error.hint(), Some("The local clock is ahead of the venue clock."));
/// ```
pub trait VendorError: StdError + Send + Sync + 'static {
    /// What the venue's answer says about the request.
    ///
    /// There is no default, because a code that is not classified must not be read as a
    /// refusal. Return [`Outcome::Unknown`] for every code the venue documents as "status
    /// unknown", and for every code the crate does not know.
    fn outcome(&self, status: StatusCode) -> Outcome;

    /// What the user can do about this error, when the venue crate knows. It is added to the
    /// message of [`Error`].
    fn hint(&self) -> Option<&str> {
        None
    }
}

/// The error of a venue client call.
///
/// - `A` is the venue's own error body, which implements [`VendorError`].
/// - `L` is the venue's rate-limit type, the same one [`Response`](crate::Response) carries.
///
/// The message of every variant is written for a person reading a log line, and it ends with
/// a hint when one is known. [`outcome`](Self::outcome) says whether the request can have
/// taken effect.
///
/// `Debug` prints the body of [`Error::Http`] and [`Error::Decode`] as its length, for example
/// `<26 bytes>`, the headers of [`Error::Http`] as their names without the values, and every
/// other field as it is. Some venues answer an account route with the API key and the IP
/// allowlist, and a gateway can set a session cookie, so `{:?}` could put them into a log. The
/// `body` and `headers` fields still hold everything. For the same reason as for the body, the `source` of [`Error::Decode`] is a
/// [`DecodeError`], and `Display` prints no value of an unreadable answer either.
#[non_exhaustive]
pub enum Error<A, L> {
    /// A parameter exceeds a limit that the venue documents. Nothing was sent, and the
    /// request is unchanged.
    Limit {
        /// The name of the parameter, in the venue's words.
        field: &'static str,
        /// The largest size the venue accepts, in the unit of the parameter's documentation.
        limit: usize,
        /// The size of the value the caller passed, in the same unit.
        actual: usize,
    },
    /// The client does not support what the call asks for. Nothing was sent.
    ///
    /// The venue was not asked, because the client knows that the venue does not document the
    /// feature for this market. Sending the request anyway could return an answer that reads
    /// as valid and means something else. The request is unchanged, so the user can send it
    /// again after changing what is unsupported.
    Unsupported {
        /// What is not supported, as a noun phrase that the message of the error completes
        /// with "is not supported". The documentation of the venue crate says why.
        what: &'static str,
    },
    /// The request could not be built or signed. Nothing was sent.
    ///
    /// A transport that retries can fail to build a later attempt after an earlier attempt
    /// was sent. It then returns the result of the earlier attempt, so this variant always
    /// means that nothing reached the venue.
    Sign(SignError),
    /// The [`Transport`](crate::Transport) returned no answer. The error says whether the
    /// request was sent. The conversion from [`TransportError`] turns [`TransportError::Build`]
    /// into [`Error::Sign`], so a value made that way never holds it. A program that builds
    /// `Error::Transport(TransportError::Build(..))` by hand can, and its
    /// [`outcome`](Error::outcome) is [`Outcome::NotSent`].
    Transport(TransportError),
    /// The venue answered with its own error body.
    Api {
        /// The HTTP status.
        status: StatusCode,
        /// The error body.
        error: A,
        /// The rate-limit facts of the same answer. They are boxed so that a `Result` that holds
        /// an [`Error`] stays small whatever the size of the venue's rate-limit type `L`.
        rate_limits: Box<L>,
    },
    /// The answer came with a body the venue did not write, for example a page from a web
    /// application firewall or a gateway error from a CDN.
    Http {
        /// The HTTP status.
        status: StatusCode,
        /// The response headers. They are boxed so that a `Result` that holds an [`Error`] stays
        /// small: the headers are larger than every other field of every variant.
        headers: Box<HeaderMap>,
        /// The raw body.
        body: Bytes,
    },
    /// The body of the answer could not be decoded.
    ///
    /// Whether the venue accepted the request is in `acceptance_stated`, because the HTTP status
    /// does not say it at every venue. A venue that sends its errors with HTTP 200 can answer
    /// 200 with a body that cannot be told from an error.
    Decode {
        /// The HTTP status.
        status: StatusCode,
        /// Whether the answer states that the venue accepted the request. The venue crate sets
        /// it from what the venue documents: a 2xx status at a venue whose status means
        /// acceptance, or a success flag in a body envelope that could be read. `false` means
        /// that nothing that could be read says whether the venue accepted the request. It
        /// never means that the venue refused the request. [`outcome`](Error::outcome) reads
        /// this field and not the status.
        acceptance_stated: bool,
        /// The raw body, kept so the user can read what the venue said.
        body: Bytes,
        /// Why the body did not decode.
        source: DecodeError,
    },
}

impl<A: VendorError, L> Error<A, L> {
    /// What is known about the fate of the request.
    ///
    /// - [`Outcome::NotSent`]: [`Error::Limit`], [`Error::Unsupported`], [`Error::Sign`], and a
    ///   [`TransportError`] that failed before a connection was made.
    /// - [`Outcome::Rejected`] or [`Outcome::Unknown`]: [`Error::Api`], as
    ///   [`VendorError::outcome`] says.
    /// - [`Outcome::Unknown`]: [`Error::Http`], because the client cannot tell whether a body
    ///   the venue did not write stands for a refusal. A [`TransportError`] that failed
    ///   after the request may have been sent, and an [`Error::Decode`] whose
    ///   `acceptance_stated` is `false`, whatever its status.
    /// - [`Outcome::SucceededUnreadable`]: [`Error::Decode`] whose `acceptance_stated` is
    ///   `true`, whatever its status.
    #[must_use]
    pub fn outcome(&self) -> Outcome {
        match self {
            Self::Limit { .. } | Self::Unsupported { .. } | Self::Sign(_) => Outcome::NotSent,
            Self::Transport(error) => match error {
                TransportError::Connect { .. } | TransportError::Build(_) => Outcome::NotSent,
                TransportError::AfterSend { .. } => Outcome::Unknown,
            },
            Self::Api { status, error, .. } => error.outcome(*status),
            Self::Decode {
                acceptance_stated: true,
                ..
            } => Outcome::SucceededUnreadable,
            Self::Http { .. }
            | Self::Decode {
                acceptance_stated: false,
                ..
            } => Outcome::Unknown,
        }
    }

    /// What the user can do about this error, when it is known.
    ///
    /// For [`Error::Api`] the venue crate's hint comes first. When the venue crate has none,
    /// an error whose [`outcome`](Self::outcome) leaves the request possibly executed gets a
    /// hint to check the venue before sending again.
    #[must_use]
    pub fn hint(&self) -> Option<&str> {
        let venue_hint = match self {
            Self::Api { error, .. } => error.hint(),
            _ => None,
        };
        venue_hint.or(match self.outcome() {
            Outcome::Unknown => Some(
                "The venue may have executed the request. \
                 Check its state on the venue before you send it again.",
            ),
            Outcome::SucceededUnreadable => Some(
                "The venue accepted the request, but its answer could not be read, \
                 so the request has probably been executed. \
                 Check its state on the venue before you send it again.",
            ),
            _ => None,
        })
    }
}

impl<A: fmt::Debug, L: fmt::Debug> fmt::Debug for Error<A, L> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Limit {
                field,
                limit,
                actual,
            } => formatter
                .debug_struct("Limit")
                .field("field", field)
                .field("limit", limit)
                .field("actual", actual)
                .finish(),
            Self::Unsupported { what } => formatter
                .debug_struct("Unsupported")
                .field("what", what)
                .finish(),
            Self::Sign(error) => formatter.debug_tuple("Sign").field(error).finish(),
            Self::Transport(error) => formatter.debug_tuple("Transport").field(error).finish(),
            Self::Api {
                status,
                error,
                rate_limits,
            } => formatter
                .debug_struct("Api")
                .field("status", status)
                .field("error", error)
                .field("rate_limits", rate_limits)
                .finish(),
            Self::Http {
                status,
                headers,
                body,
            } => formatter
                .debug_struct("Http")
                .field("status", status)
                .field("headers", &HeaderNames(headers))
                .field("body", &format_args!("<{} bytes>", body.len()))
                .finish(),
            Self::Decode {
                status,
                acceptance_stated,
                body,
                source,
            } => formatter
                .debug_struct("Decode")
                .field("status", status)
                .field("acceptance_stated", acceptance_stated)
                .field("body", &format_args!("<{} bytes>", body.len()))
                .field("source", source)
                .finish(),
        }
    }
}

impl<A: VendorError, L> fmt::Display for Error<A, L> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Limit {
                field,
                limit,
                actual,
            } => write!(
                formatter,
                "`{field}` is {actual}, but the venue allows at most {limit}, so nothing was sent"
            ),
            Self::Unsupported { what } => {
                write!(formatter, "{what} is not supported, so nothing was sent")
            }
            Self::Sign(error) => write!(formatter, "{error}, so nothing was sent"),
            Self::Transport(error) => write!(formatter, "{error}"),
            Self::Api { status, error, .. } => {
                write!(
                    formatter,
                    "the venue answered HTTP {status} with an error: {error}"
                )
            }
            Self::Http { status, body, .. } => write!(
                formatter,
                "the answer was HTTP {status} with a body of {} bytes that the venue did not write",
                body.len()
            ),
            Self::Decode { status, source, .. } => {
                write!(
                    formatter,
                    "the HTTP {status} answer could not be decoded: {source}"
                )
            }
        }?;
        match self.hint() {
            Some(hint) => write!(formatter, ". Hint: {hint}"),
            None => Ok(()),
        }
    }
}

impl<A: VendorError, L: fmt::Debug> StdError for Error<A, L> {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::Limit { .. } | Self::Unsupported { .. } | Self::Http { .. } => None,
            Self::Sign(error) => Some(error),
            Self::Transport(error) => Some(error),
            Self::Api { error, .. } => Some(error),
            Self::Decode { source, .. } => Some(source),
        }
    }
}

impl<A, L> From<SignError> for Error<A, L> {
    fn from(error: SignError) -> Self {
        Self::Sign(error)
    }
}

impl<A, L> From<TransportError> for Error<A, L> {
    fn from(error: TransportError) -> Self {
        match error {
            TransportError::Build(error) => Self::Sign(error),
            other => Self::Transport(other),
        }
    }
}
