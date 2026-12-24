//! [`Connection`], one open connection to a venue.

use super::{Connector, Error, Event, Login, Message, Protocol, Socket};

/// One open connection to a venue: a [`Protocol`] on a [`Socket`].
///
/// It does nothing by itself. It never connects again, subscribes again, renews a key, keeps an
/// order book or sends a ping, and it has no timer. A program that wants any of these writes it
/// around the connection, and it then knows when it happens.
///
/// Call [`next`](Self::next) all the time. The socket answers a ping frame of the server only
/// while a call of `next` runs, and a server can close a connection that leaves its pings
/// unanswered.
///
/// # Examples
///
/// Reads events until the connection ends. When nothing arrives for a while, it sends one ping,
/// and when that brings no message either, it gives the connection up. A dead connection can
/// otherwise look like a quiet one for many minutes.
///
/// ```
/// use std::time::Duration;
///
/// use hfat_core::ws::{Connection, Connector, Error, Event, Protocol};
/// use tokio::time::timeout;
///
/// async fn read<C: Connector, P: Protocol>(
///     connector: &C,
///     protocol: P,
///     subscriptions: &[P::Subscription],
/// ) -> Result<(), Error> {
///     // Half of the time after which the venue closes a silent connection, where it states one.
///     let quiet = protocol
///         .idle_limit()
///         .map_or(Duration::from_secs(20), |limit| limit / 2);
///     let mut connection = Connection::open(connector, protocol).await?;
///     connection.subscribe(subscriptions).await?;
///     let mut is_ping_unanswered = false;
///     loop {
///         let Ok(event) = timeout(quiet, connection.next()).await else {
///             if is_ping_unanswered {
///                 return Err(Error::lost("no answer to a ping"));
///             }
///             connection.ping().await?;
///             is_ping_unanswered = true;
///             continue;
///         };
///         is_ping_unanswered = false;
///         match event? {
///             Event::Data(data) => println!("{data:?}"),
///             Event::Refused(refusal) => println!("refused: {refusal:?}"),
///             other => println!("{other:?}"),
///         }
///     }
/// }
/// ```
///
/// A program that must stay connected calls such a function in a loop, waits between two calls,
/// and treats every order book as lost after each of them.
#[derive(Debug)]
pub struct Connection<P, S> {
    protocol: P,
    socket: S,
}

impl<P: Protocol, S: Socket> Connection<P, S> {
    /// Opens a connection with the address and the headers of the venue.
    ///
    /// # Errors
    ///
    /// - [`Error::Message`]: the handshake request could not be built.
    /// - [`Error::HandshakeRefused`] or [`Error::Connect`]: no connection was made.
    pub async fn open<C: Connector<Socket = S>>(connector: &C, protocol: P) -> Result<Self, Error> {
        let socket = connector.connect(protocol.handshake()?).await?;
        Ok(Self { protocol, socket })
    }

    /// The protocol of the venue, for a message that has no method here.
    #[must_use]
    pub fn protocol(&self) -> &P {
        &self.protocol
    }

    /// Sends the subscriptions. The answers of the venue arrive as events, and data can arrive
    /// before them.
    ///
    /// # Errors
    ///
    /// - [`Error::Message`]: a message could not be built. Nothing was sent.
    /// - [`Error::Closed`] or [`Error::Lost`]: the connection ended.
    pub async fn subscribe(&mut self, subscriptions: &[P::Subscription]) -> Result<(), Error> {
        let messages = self.protocol.subscribe(subscriptions)?;
        self.send_all(messages).await
    }

    /// Ends the subscriptions. The answers of the venue arrive as events, and data can still
    /// arrive before them.
    ///
    /// # Errors
    ///
    /// - [`Error::Message`]: a message could not be built. Nothing was sent.
    /// - [`Error::Closed`] or [`Error::Lost`]: the connection ended.
    pub async fn unsubscribe(&mut self, subscriptions: &[P::Subscription]) -> Result<(), Error> {
        let messages = self.protocol.unsubscribe(subscriptions)?;
        self.send_all(messages).await
    }

    /// Sends the ping of the venue, which it answers with [`Event::Pong`].
    ///
    /// # Errors
    ///
    /// - [`Error::Message`]: the message could not be built.
    /// - [`Error::Closed`] or [`Error::Lost`]: the connection ended.
    pub async fn ping(&mut self) -> Result<(), Error> {
        let ping = self.protocol.ping()?;
        self.socket.send(ping).await
    }

    /// Sends a message that the program built, for example one with a request id.
    ///
    /// # Errors
    ///
    /// - [`Error::Message`]: the message cannot be sent as a WebSocket message.
    /// - [`Error::Closed`] or [`Error::Lost`]: the connection ended.
    pub async fn send(&mut self, message: Message) -> Result<(), Error> {
        self.socket.send(message).await
    }

    /// The next event.
    ///
    /// It is cancel safe, so it fits into a timeout and into `tokio::select!`: a dropped future
    /// loses no event.
    ///
    /// # Errors
    ///
    /// - [`Error::Closed`]: the server closed the connection, with its code and reason.
    /// - [`Error::Lost`]: the connection ended without a close frame.
    ///
    /// Every later call returns the end again.
    pub async fn next(&mut self) -> Result<Event<P::Vocabulary>, Error> {
        let message = self.socket.receive().await?;
        Ok(self.protocol.decode(&message))
    }

    /// Sends a close frame and drops the connection. It does not wait for the answer of the
    /// server.
    ///
    /// # Errors
    ///
    /// The connection had ended already, or it broke before the frame left.
    pub async fn close(mut self) -> Result<(), Error> {
        self.socket.close().await
    }

    async fn send_all(&mut self, messages: Vec<Message>) -> Result<(), Error> {
        for message in messages {
            self.socket.send(message).await?;
        }
        Ok(())
    }
}

impl<P: Login, S: Socket> Connection<P, S> {
    /// Sends the login and does not wait for the answer, because other events can arrive before
    /// it. Wait for [`Event::LoggedIn`] before you subscribe to a channel that needs the login.
    ///
    /// # Errors
    ///
    /// - [`Error::Message`]: the login could not be built or signed.
    /// - [`Error::Closed`] or [`Error::Lost`]: the connection ended.
    pub async fn login(&mut self) -> Result<(), Error> {
        let login = self.protocol.login()?;
        self.socket.send(login).await
    }
}
