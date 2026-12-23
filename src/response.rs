//! The value that every successful venue client call returns.

use std::fmt;

use http::{HeaderMap, StatusCode};

use crate::header_names::HeaderNames;

/// The data of a successful call, with what else the venue answered.
///
/// `L` is the venue's own rate-limit type. A venue crate exports an alias such as
/// `type Response<T> = hfat_core::Response<T, RateLimits>`. Venues report different facts,
/// for example how much of a window is used, how much remains, when the window resets, or how
/// long to wait before the next request, so no one neutral type serves them all.
///
/// A header that the venue crate cannot parse never fails the call. It stays readable
/// through [`headers`](Self::headers).
///
/// `Debug` prints the names of the headers and not their values, because a value can be a
/// session cookie, and `{:?}` would put it into a log.
#[derive(Clone)]
#[non_exhaustive]
pub struct Response<T, L> {
    /// The decoded body.
    pub data: T,
    /// The rate-limit facts of this answer.
    pub rate_limits: L,
    /// The HTTP status.
    pub status: StatusCode,
    headers: HeaderMap,
}

impl<T: fmt::Debug, L: fmt::Debug> fmt::Debug for Response<T, L> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Response")
            .field("data", &self.data)
            .field("rate_limits", &self.rate_limits)
            .field("status", &self.status)
            .field("headers", &HeaderNames(&self.headers))
            .finish()
    }
}

impl<T, L> Response<T, L> {
    /// Assembles a response. A venue crate calls it after it decoded the body.
    #[must_use]
    pub fn new(data: T, rate_limits: L, status: StatusCode, headers: HeaderMap) -> Self {
        Self {
            data,
            rate_limits,
            status,
            headers,
        }
    }

    /// The response headers, exactly as the venue sent them.
    #[must_use]
    pub fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    /// Drops everything except the decoded body.
    #[must_use]
    pub fn into_data(self) -> T {
        self.data
    }
}
