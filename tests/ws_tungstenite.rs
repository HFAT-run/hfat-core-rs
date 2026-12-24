//! `Connection` and `TungsteniteConnector` against a local server on a loopback port. No venue is
//! called.
//!
//! The server writes its frames as bytes, so the tests do not depend on the library under test for
//! what a frame is.

#![cfg(feature = "ws-tungstenite")]

use std::convert::Infallible;
use std::error::Error as StdError;
use std::fmt::Debug;
use std::time::Duration;

use futures_util::StreamExt;
use hfat_core::bytes::Bytes;
use hfat_core::http::{Request, StatusCode};
use hfat_core::ws::{
    Close, Connection, Connector, Error, Event, Message, MessageError, Protocol, Socket,
    TungsteniteConnector, TungsteniteSocket, Vocabulary,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message as ServerMessage;

const FAR_TOO_LONG: Duration = Duration::from_secs(10);

/// A protocol whose texts are its data.
struct Texts {
    address: String,
}

#[derive(Debug)]
struct TextVocabulary;

impl Vocabulary for TextVocabulary {
    type Data = Bytes;
    type Acknowledgement = Infallible;
    type LoggedIn = Infallible;
    type Refusal = Infallible;
    type SubscriptionEnd = Infallible;
    type Notice = Infallible;
}

impl Protocol for Texts {
    type Vocabulary = TextVocabulary;
    type Subscription = &'static str;

    fn handshake(&self) -> Result<Request<()>, MessageError> {
        Ok(request(&self.address))
    }

    fn subscribe(&self, subscriptions: &[&'static str]) -> Result<Vec<Message>, MessageError> {
        Ok(subscriptions
            .iter()
            .map(|text| Message::text(*text))
            .collect())
    }

    fn unsubscribe(&self, subscriptions: &[&'static str]) -> Result<Vec<Message>, MessageError> {
        self.subscribe(subscriptions)
    }

    fn ping(&self) -> Result<Message, MessageError> {
        Ok(Message::text("ping"))
    }

    fn idle_limit(&self) -> Option<Duration> {
        None
    }

    fn decode(&self, message: &Message) -> Event<TextVocabulary> {
        match message {
            Message::Text(text) => Event::Data(text.clone()),
            other => Event::Unknown(other.clone()),
        }
    }
}

fn request(address: &str) -> Request<()> {
    Request::builder().uri(address).body(()).unwrap()
}

async fn listener() -> (TcpListener, String) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("ws://{}/ws", listener.local_addr().unwrap());
    (listener, address)
}

async fn accept(listener: TcpListener) -> WebSocketStream<TcpStream> {
    let (stream, _) = listener.accept().await.unwrap();
    tokio_tungstenite::accept_async(stream).await.unwrap()
}

/// Writes bytes below the WebSocket layer of the server.
async fn write(server: &mut WebSocketStream<TcpStream>, bytes: &[u8]) {
    server.get_mut().write_all(bytes).await.unwrap();
}

/// The close frame that a call returned as the end of the connection.
#[track_caller]
fn closed(outcome: Result<impl Debug, Error>) -> Close {
    match outcome {
        Err(Error::Closed(close)) => close,
        other => panic!("{other:?}"),
    }
}

async fn connect(address: &str) -> TungsteniteSocket {
    let connector = TungsteniteConnector::new().unwrap();
    connector.connect(request(address)).await.unwrap()
}

/// The first byte is the end flag (0x80) and the kind of the frame: 0 continues a message, 1 is
/// text, 2 is binary, 8 closes and 9 is a ping. The second byte is the length.
const TEXT_IN_TWO_FRAMES_AROUND_A_PING: &[u8] = b"\x01\x03one\x89\x02hi\x80\x04 two";

#[tokio::test]
async fn a_session_joins_fragments_answers_a_ping_and_returns_the_close_code() {
    let (listener, address) = listener().await;
    let server = tokio::spawn(async move {
        let mut server = accept(listener).await;
        for expected in ["first", "second"] {
            let received = server.next().await.unwrap().unwrap();
            assert_eq!(received, ServerMessage::text(expected));
        }
        write(&mut server, TEXT_IN_TWO_FRAMES_AROUND_A_PING).await;
        let answer = server.next().await.unwrap().unwrap();
        assert_eq!(answer, ServerMessage::Pong(Bytes::from_static(b"hi")));
        write(&mut server, b"\x82\x01\x07\x88\x02\x03\xe8").await;
        server
    });

    let client = tokio::spawn(async move {
        let connector = TungsteniteConnector::new().unwrap();
        let mut connection = Connection::open(&connector, Texts { address })
            .await
            .unwrap();

        let not_text = Message::Text(Bytes::from_static(&[0xff]));
        let refused = connection.send(not_text).await.unwrap_err();
        assert!(
            matches!(refused, Error::Message(MessageError::NotUtf8)),
            "{refused:?}"
        );
        assert!(refused.is_connection_usable());

        connection.subscribe(&["first", "second"]).await.unwrap();
        let events = [
            connection.next().await.unwrap(),
            connection.next().await.unwrap(),
        ];
        assert_eq!(
            format!("{events:?}"),
            r#"[Data(b"one two"), Unknown(Binary(<1 bytes>))]"#
        );
        assert_eq!(closed(connection.next().await), Close::new(Some(1000), ""));
    });
    timeout(FAR_TOO_LONG, client).await.unwrap().unwrap();
    server.await.unwrap();
}

/// The server sends its close frame and keeps the TCP connection open, so a socket that waits for
/// the end of TCP runs into the timeout.
#[tokio::test]
async fn a_close_frame_ends_the_connection_at_once_and_every_later_call_repeats_it() {
    let cases: [(&[u8], Close); 3] = [
        (
            b"\x88\x09\x0f\xa4no data",
            Close::new(Some(4004), "no data"),
        ),
        (b"\x88\x00", Close::new(None, "")),
        (
            b"\x88\x02\x03\xee",
            Close::new(Some(1002), "Protocol violation"),
        ),
    ];
    for (frame, expected) in cases {
        let (listener, address) = listener().await;
        let server = tokio::spawn(async move {
            let mut server = accept(listener).await;
            write(&mut server, frame).await;
            let answer = server.next().await.unwrap().unwrap();
            assert!(answer.is_close(), "{answer:?}");
            server
        });

        let mut socket = connect(&address).await;
        for _ in 0..2 {
            let end = timeout(FAR_TOO_LONG, socket.receive()).await.unwrap();
            assert_eq!(closed(end), expected);
        }
        let sent = socket.send(Message::text("late")).await;
        assert_eq!(closed(sent), expected);
        timeout(FAR_TOO_LONG, server).await.unwrap().unwrap();
    }
}

#[tokio::test]
async fn an_end_without_a_close_frame_is_lost_on_every_call() {
    let (listener, address) = listener().await;
    let server = tokio::spawn(async move { drop(accept(listener).await) });
    let mut socket = connect(&address).await;
    server.await.unwrap();
    for _ in 0..2 {
        let end = timeout(FAR_TOO_LONG, socket.receive()).await.unwrap();
        assert!(matches!(end, Err(Error::Lost { .. })), "{end:?}");
    }
}

#[tokio::test]
async fn closing_sends_a_close_frame() {
    let (listener, address) = listener().await;
    let server = tokio::spawn(async move { accept(listener).await.next().await });
    let connector = TungsteniteConnector::new().unwrap();
    let connection = Connection::open(&connector, Texts { address })
        .await
        .unwrap();
    connection.close().await.unwrap();
    let received = timeout(FAR_TOO_LONG, server).await.unwrap().unwrap();
    assert_eq!(received.unwrap().unwrap(), ServerMessage::Close(None));
}

#[tokio::test]
async fn dropping_a_receive_in_the_middle_of_a_message_loses_nothing() {
    let (listener, address) = listener().await;
    let (go_on, wait) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move {
        let mut server = accept(listener).await;
        write(&mut server, b"\x81\x07one").await;
        wait.await.unwrap();
        write(&mut server, b" two").await;
        server
    });
    let mut socket = connect(&address).await;
    let interrupted = timeout(Duration::from_millis(100), socket.receive()).await;
    assert!(interrupted.is_err(), "{interrupted:?}");
    go_on.send(()).unwrap();
    let message = timeout(FAR_TOO_LONG, socket.receive()).await.unwrap();
    assert_eq!(message.unwrap(), Message::text("one two"));
    server.await.unwrap();
}

/// A handshake that the server answers with an HTTP error, and the headers that reached it.
#[tokio::test]
async fn a_refused_handshake_keeps_the_answer_and_the_venue_headers_reach_the_server() {
    let (listener, address) = listener().await;
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut received = Vec::new();
        while !received.ends_with(b"\r\n\r\n") {
            received.push(stream.read_u8().await.unwrap());
        }
        let answer =
            b"HTTP/1.1 429 Too Many Requests\r\nretry-after: 7\r\ncontent-length: 4\r\n\r\nslow";
        stream.write_all(answer).await.unwrap();
        String::from_utf8(received).unwrap().to_lowercase()
    });
    let request = Request::builder()
        .uri(address)
        .header("X-Venue", "1")
        .header("X-Venue", "2")
        .body(())
        .unwrap();
    let connector = TungsteniteConnector::new().unwrap();
    let error = connector.connect(request).await.unwrap_err();

    let Error::HandshakeRefused {
        status,
        headers,
        body,
    } = error
    else {
        panic!("{error:?}");
    };
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(headers["retry-after"], "7");
    assert_eq!(body, "slow");
    let received = server.await.unwrap();
    assert!(received.starts_with("get /ws http/1.1\r\n"), "{received}");
    for header in ["x-venue: 1\r\n", "x-venue: 2\r\n"] {
        assert!(received.contains(header), "{received}");
    }
}

/// The server reads the first byte and hangs up, so no certificate is needed.
#[tokio::test]
async fn a_wss_address_starts_with_tls_and_its_failure_does_not_print_the_address() {
    let (listener, address) = listener().await;
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        stream.read_u8().await.unwrap()
    });
    let address = address.replace("ws://", "wss://") + "?listenKey=SECRET";
    let connector = TungsteniteConnector::new().unwrap();
    let error = connector.connect(request(&address)).await.unwrap_err();

    assert_eq!(server.await.unwrap(), 0x16);
    assert!(matches!(error, Error::Connect { .. }), "{error:?}");
    let mut next: Option<&dyn StdError> = Some(&error);
    while let Some(current) = next {
        let text = format!("{current} {current:?}");
        assert!(!text.contains("SECRET"), "{text}");
        next = current.source();
    }
}
