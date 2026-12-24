//! [`TungsteniteConnector`], the default [`Connector`], built on `tokio-tungstenite` and `rustls`.

use std::fmt;
use std::sync::Arc;

use bytes::Bytes;
use futures_util::{FutureExt as _, SinkExt, StreamExt as _};
use rustls_platform_verifier::BuilderVerifierExt as _;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::crypto::CryptoProvider;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, Error as TlsError};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;
use tokio_tungstenite::tungstenite::{Error as LibraryError, Message as LibraryMessage, Utf8Bytes};

use super::{Close, Connector, Error, Message, MessageError, Socket};

/// A [`Connector`] that opens each connection through `tokio-tungstenite`, with TLS from `rustls`
/// and the certificate check of the operating system.
///
/// It runs inside a `tokio` runtime. It has no timeout, so wrap the call that connects in one. It
/// uses no proxy and offers no compression. A program that needs either implements [`Connector`].
///
/// # TLS provider
///
/// The connector uses the `rustls` crypto provider that the program installed. When there is none,
/// the feature `ws-tungstenite` brings the `aws-lc-rs` provider, and with only the feature
/// `ws-tungstenite-no-provider` [`new`](Self::new) fails.
///
/// # Close codes
///
/// A code that the WebSocket protocol forbids in a close frame, such as 1006 or an unassigned one
/// from 1016 to 2999, arrives as code 1002 with the reason `Protocol violation`, because the
/// library replaces it. The codes from 3000 to 4999, where a venue puts its own, arrive as sent.
///
/// # Logs
///
/// The library writes the handshake request and the messages in both directions through the `log`
/// crate at the level `trace`, a login with its key included. A program that collects that level
/// leaves out the target `tungstenite`.
#[derive(Clone)]
pub struct TungsteniteConnector {
    tls: Arc<ClientConfig>,
}

impl TungsteniteConnector {
    /// A connector with the root certificates of the operating system.
    ///
    /// It can read them from disk, so make one connector and use it for every connection.
    ///
    /// # Errors
    ///
    /// [`Error::Connect`]: the root certificates could not be read, or there is no TLS provider,
    /// as the documentation of the type says.
    pub fn new() -> Result<Self, Error> {
        let provider = CryptoProvider::get_default()
            .cloned()
            .or_else(bundled_provider)
            .ok_or_else(|| Error::connect("no rustls crypto provider is installed"))?;
        let tls = tls_config(provider).map_err(Error::connect)?;
        Ok(Self { tls: Arc::new(tls) })
    }
}

impl fmt::Debug for TungsteniteConnector {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TungsteniteConnector")
            .finish_non_exhaustive()
    }
}

#[cfg(feature = "ws-tungstenite")]
#[expect(
    clippy::unnecessary_wraps,
    reason = "the build without a provider returns None"
)]
fn bundled_provider() -> Option<Arc<CryptoProvider>> {
    Some(Arc::new(
        tokio_rustls::rustls::crypto::aws_lc_rs::default_provider(),
    ))
}

#[cfg(not(feature = "ws-tungstenite"))]
fn bundled_provider() -> Option<Arc<CryptoProvider>> {
    None
}

fn tls_config(provider: Arc<CryptoProvider>) -> Result<ClientConfig, TlsError> {
    Ok(ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_platform_verifier()?
        .with_no_client_auth())
}

impl Connector for TungsteniteConnector {
    type Socket = TungsteniteSocket;

    async fn connect(&self, request: http::Request<()>) -> Result<TungsteniteSocket, Error> {
        let (parts, ()) = request.into_parts();
        let stream = self.open_stream(&parts.uri).await?;
        let mut request = parts.uri.into_client_request().map_err(Error::connect)?;
        request.headers_mut().extend(parts.headers);
        match tokio_tungstenite::client_async(request, stream).await {
            Ok((stream, _)) => Ok(TungsteniteSocket {
                stream,
                close: None,
            }),
            Err(LibraryError::Http(response)) => {
                let (parts, body) = response.into_parts();
                Err(Error::HandshakeRefused {
                    status: parts.status,
                    headers: Box::new(parts.headers),
                    body: body.map_or_else(Bytes::new, Bytes::from),
                })
            }
            Err(error) => Err(Error::connect(error)),
        }
    }
}

impl TungsteniteConnector {
    async fn open_stream(&self, address: &http::Uri) -> Result<Box<dyn ByteStream>, Error> {
        let (is_encrypted, default_port) = match address.scheme_str() {
            Some("wss") => (true, 443),
            Some("ws") => (false, 80),
            _ => {
                return Err(Error::connect(
                    "the scheme of the address is not wss and not ws",
                ));
            }
        };
        let host = address
            .host()
            .ok_or_else(|| Error::connect("the address names no host"))?;
        let host = host.trim_start_matches('[').trim_end_matches(']');
        let port = address.port_u16().unwrap_or(default_port);
        let stream = TcpStream::connect((host, port))
            .await
            .map_err(Error::connect)?;
        stream.set_nodelay(true).map_err(Error::connect)?;
        if !is_encrypted {
            return Ok(Box::new(stream));
        }
        let name = ServerName::try_from(host.to_owned()).map_err(Error::connect)?;
        let stream = TlsConnector::from(Arc::clone(&self.tls))
            .connect(name, stream)
            .await
            .map_err(Error::connect)?;
        Ok(Box::new(stream))
    }
}

trait ByteStream: AsyncRead + AsyncWrite + Unpin + Send {}

impl<S: AsyncRead + AsyncWrite + Unpin + Send> ByteStream for S {}

/// The [`Socket`] that a [`TungsteniteConnector`] opens.
pub struct TungsteniteSocket {
    stream: WebSocketStream<Box<dyn ByteStream>>,
    close: Option<Close>,
}

impl fmt::Debug for TungsteniteSocket {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TungsteniteSocket")
            .field("close", &self.close)
            .finish_non_exhaustive()
    }
}

impl TungsteniteSocket {
    fn check_open(&self) -> Result<(), Error> {
        match &self.close {
            Some(close) => Err(Error::Closed(close.clone())),
            None => Ok(()),
        }
    }
}

impl Socket for TungsteniteSocket {
    async fn receive(&mut self) -> Result<Message, Error> {
        self.check_open()?;
        loop {
            match self.stream.next().await {
                Some(Ok(LibraryMessage::Text(text))) => return Ok(Message::Text(text.into())),
                Some(Ok(LibraryMessage::Binary(bytes))) => return Ok(Message::Binary(bytes)),
                Some(Ok(LibraryMessage::Close(frame))) => {
                    let close = match frame {
                        Some(frame) => Close::new(Some(frame.code.into()), frame.reason.as_str()),
                        None => Close::new(None, ""),
                    };
                    self.close = Some(close.clone());
                    let _ = self.stream.flush().now_or_never();
                    return Err(Error::Closed(close));
                }
                Some(Ok(
                    LibraryMessage::Ping(_) | LibraryMessage::Pong(_) | LibraryMessage::Frame(_),
                )) => {}
                Some(Err(error)) => return Err(Error::lost(error)),
                None => return Err(Error::lost("the connection has ended")),
            }
        }
    }

    async fn send(&mut self, message: Message) -> Result<(), Error> {
        self.check_open()?;
        let message = match message {
            Message::Text(bytes) => {
                LibraryMessage::Text(Utf8Bytes::try_from(bytes).map_err(|_| MessageError::NotUtf8)?)
            }
            Message::Binary(bytes) => LibraryMessage::Binary(bytes),
        };
        self.stream.send(message).await.map_err(Error::lost)
    }

    async fn close(&mut self) -> Result<(), Error> {
        self.check_open()?;
        SinkExt::close(&mut self.stream).await.map_err(Error::lost)
    }
}
