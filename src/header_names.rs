//! The form in which `Debug` prints response headers, for [`Response`](crate::Response),
//! [`Error::Http`](crate::Error::Http) and the refused handshake of a WebSocket.

use std::fmt;

use http::HeaderMap;

/// The names of the headers, each once, without the values, because a value can be a session
/// cookie.
pub(crate) struct HeaderNames<'a>(pub(crate) &'a HeaderMap);

impl fmt::Debug for HeaderNames<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_list().entries(self.0.keys()).finish()
    }
}
