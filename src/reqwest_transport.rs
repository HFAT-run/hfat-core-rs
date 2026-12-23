//! The default [`Transport`], built on the `reqwest` HTTP client.

use std::time::Duration;

use bytes::Bytes;

use crate::{BuildRequest, Endpoint, SignError, Transport, TransportError};

/// A [`Transport`] that sends each request once through a `reqwest` client.
///
/// It calls `build` once per send and never retries, so every request carries the timestamp
/// of one signing. A retry belongs to a middleware that calls `build` again.
///
/// It serves every venue: it implements `Transport<I>` for every endpoint id `I` and ignores
/// the id.
///
/// The transport follows no redirect. A redirect would send the request again to another
/// address without a new signature and without the caller knowing, so the 3xx answer is
/// returned as it is.
///
/// A transport that [`new`](Self::new) builds gives up on a request after
/// [`DEFAULT_TIMEOUT`](Self::DEFAULT_TIMEOUT). It does not retry and does not limit the rate. Those
/// belong to the transport of the program.
///
/// Its errors leave out the URL of the request, because the query can hold the signature and,
/// on some routes, the API key, and the text of an error reaches logs.
///
/// Which TLS provider reqwest uses depends on the features of this crate. The feature
/// `reqwest` links the `aws-lc-rs` provider. With only the feature `reqwest-no-provider`, the
/// program installs a rustls crypto provider before it builds a client, and reqwest panics
/// when it finds none. A program whose dependencies enable two providers installs one too,
/// because rustls cannot choose between them.
#[derive(Debug, Clone)]
pub struct ReqwestTransport {
    client: reqwest_client::Client,
}

impl ReqwestTransport {
    /// The timeout of a transport that [`new`](Self::new) builds: 10 seconds.
    ///
    /// It leaves a slow answer room, and it stops a stalled connection from holding a task for
    /// ever. It is not tuned to any venue. A program whose requests need more time sets its own
    /// value through [`from_client`](Self::from_client).
    pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

    /// A transport with reqwest's defaults: its connection pool, its root certificates and its
    /// proxy settings from the environment. It sets two things of its own: a timeout of
    /// [`DEFAULT_TIMEOUT`](Self::DEFAULT_TIMEOUT) and the redirect policy.
    ///
    /// The timeout covers the whole request, from the start of the connection to the end of the
    /// body of the answer. A request that does not finish in time and that was already sent fails
    /// with [`TransportError::AfterSend`], and [`Error::outcome`](crate::Error::outcome) returns
    /// `Unknown` for it, because the exchange can have executed the request. To set another
    /// timeout, build the client yourself and pass it to [`from_client`](Self::from_client), which
    /// shows how.
    ///
    /// # Errors
    ///
    /// The error of reqwest when the client cannot be built.
    ///
    /// # Panics
    ///
    /// With only the feature `reqwest-no-provider`, when the program has installed no rustls
    /// crypto provider.
    pub fn new() -> Result<Self, reqwest_client::Error> {
        let client = reqwest_client::Client::builder()
            .timeout(Self::DEFAULT_TIMEOUT)
            .redirect(reqwest_client::redirect::Policy::none())
            .build()?;
        Ok(Self { client })
    }

    /// A transport that sends through a client that the caller built, with the caller's root
    /// certificates, proxy, timeouts and redirect policy.
    ///
    /// The caller owns the timeout and the redirect policy of the client.
    ///
    /// A client from `Client::builder()` follows up to ten redirects. A redirect sends the
    /// request again to the address in the answer, with the old signature and without a new
    /// call of the [`BuildRequest`] closure. On a 307 or 308 answer the method and the body are
    /// the same. On a 301 or 302 answer a POST becomes a GET without a body. The headers of the
    /// request go along too, and when the host changes reqwest removes only the standard
    /// `Authorization`, `Cookie` and `Proxy-Authorization` headers, so a custom API key header
    /// reaches the other host. So a client that is built here needs
    /// `redirect(Policy::none())`, as [`new`](Self::new) sets it, and the 3xx answer then
    /// returns to the caller as it is.
    ///
    /// # Examples
    ///
    /// A client with a timeout of 30 seconds instead of [`DEFAULT_TIMEOUT`](Self::DEFAULT_TIMEOUT),
    /// with the redirect policy kept off. Which value is right depends on the program. A request
    /// that times out after it was sent can have taken effect, and
    /// [`Error::outcome`](crate::Error::outcome) says how to read that.
    ///
    /// ```
    /// # #[cfg(feature = "reqwest")]
    /// # {
    /// # use reqwest_client as reqwest;
    /// use std::time::Duration;
    ///
    /// use hfat_core::ReqwestTransport;
    /// use reqwest::redirect::Policy;
    ///
    /// let client = reqwest::Client::builder()
    ///     .timeout(Duration::from_secs(30))
    ///     .redirect(Policy::none())
    ///     .build()?;
    /// let transport = ReqwestTransport::from_client(client);
    /// # let _ = transport;
    /// # }
    /// # Ok::<(), reqwest_client::Error>(())
    /// ```
    #[must_use]
    pub fn from_client(client: reqwest_client::Client) -> Self {
        Self { client }
    }
}

impl<I: Send + Sync> Transport<I> for ReqwestTransport {
    async fn send(
        &self,
        _endpoint: &Endpoint<I>,
        build: &BuildRequest<'_>,
    ) -> Result<http::Response<Bytes>, TransportError> {
        let request = build()?;
        let request = reqwest_client::Request::try_from(request)
            .map_err(|error| TransportError::Build(SignError::new(error.without_url())))?;

        let response = self.client.execute(request).await.map_err(classify)?;

        let mut answer = http::Response::new(Bytes::new());
        *answer.status_mut() = response.status();
        *answer.version_mut() = response.version();
        *answer.headers_mut() = response.headers().clone();
        *answer.body_mut() = response
            .bytes()
            .await
            .map_err(|error| TransportError::after_send(error.without_url()))?;
        Ok(answer)
    }
}

/// Sorts a reqwest failure by how far the request got, and drops its URL.
fn classify(error: reqwest_client::Error) -> TransportError {
    let error = error.without_url();
    if error.is_connect() {
        TransportError::connect(error)
    } else if error.is_builder() {
        TransportError::Build(SignError::new(error))
    } else {
        TransportError::after_send(error)
    }
}
