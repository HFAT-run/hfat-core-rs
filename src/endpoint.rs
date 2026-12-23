//! The description of one venue endpoint, as a [`Transport`](crate::Transport) sees it.

use http::Method;

/// Which credentials a request to an endpoint needs.
///
/// A [`Transport`](crate::Transport) uses it to decide how to treat the request, for example
/// which rate-limit pool the call belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AuthKind {
    /// No credentials. Anyone can call the endpoint.
    Public,
    /// The API key is sent, and the request is not signed.
    KeyOnly,
    /// The API key is sent and the request is signed.
    Signed,
}

/// A static description of one venue endpoint.
///
/// `I` is the venue crate's endpoint id: an enum with one variant per endpoint. A venue crate
/// declares one `Endpoint` per endpoint it implements and passes it to
/// [`Transport::send`](crate::Transport::send) on every call. A
/// [`Transport`](crate::Transport) that serves one venue matches `I` exhaustively, so a new
/// endpoint cannot be added to the venue crate without the transport deciding what to do with
/// it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Endpoint<I> {
    /// Identifies the endpoint. Several endpoints can share one HTTP path, so the id is not
    /// derived from the path.
    pub id: I,
    /// The HTTP method.
    pub method: Method,
    /// The path as the venue documents it, for example `/orders`.
    pub path_template: &'static str,
    /// Which credentials the endpoint needs.
    pub auth: AuthKind,
}

impl<I> Endpoint<I> {
    /// Describes an endpoint. The function is `const`, so a venue crate can declare its
    /// endpoints as constants.
    #[must_use]
    pub const fn new(id: I, method: Method, path_template: &'static str, auth: AuthKind) -> Self {
        Self {
            id,
            method,
            path_template,
            auth,
        }
    }
}
