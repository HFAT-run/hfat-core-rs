//! `ReqwestTransport` against a local HTTP server on a loopback port. No venue is called.

#![cfg(any(feature = "reqwest", feature = "reqwest-no-provider"))]

#[cfg(feature = "reqwest")]
mod with_provider {

    use std::net::SocketAddr;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use hfat_core::bytes::Bytes;
    use hfat_core::http::{Method, Request, StatusCode};
    use hfat_core::{AuthKind, Endpoint, ReqwestTransport, SignError, Transport, TransportError};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    enum TestEndpointId {
        Order,
    }

    const ENDPOINT: Endpoint<TestEndpointId> = Endpoint::new(
        TestEndpointId::Order,
        Method::POST,
        "/v1/order",
        AuthKind::Signed,
    );

    /// A query as a venue that signs in the query writes it. No error text can hold it.
    const SECRET_QUERY: &str = "apiKey=SECRET-KEY&signature=SECRET-SIGNATURE";

    fn request_with_secret_query(url_up_to_the_path: &str) -> Request<Bytes> {
        Request::builder()
            .uri(format!("{url_up_to_the_path}/v1/order?{SECRET_QUERY}"))
            .body(Bytes::new())
            .unwrap()
    }

    /// Fails when `{}` or `{:?}` of the error, or of any error in its chain of sources, holds
    /// the query.
    fn assert_prints_no_query(error: &TransportError) {
        let mut next: Option<&dyn std::error::Error> = Some(error);
        while let Some(current) = next {
            for text in [current.to_string(), format!("{current:?}")] {
                assert!(!text.contains("SECRET"), "{text}");
            }
            next = current.source();
        }
    }

    /// Reads one HTTP request, headers and body, and returns it as text.
    async fn read_request(stream: &mut TcpStream) -> String {
        let mut received = Vec::new();
        let mut chunk = [0_u8; 1024];
        let header_end = loop {
            let read = stream.read(&mut chunk).await.unwrap();
            assert!(read > 0, "the client closed before it finished the request");
            received.extend_from_slice(&chunk[..read]);
            if let Some(position) = received.windows(4).position(|window| window == b"\r\n\r\n") {
                break position + 4;
            }
        };
        let headers = String::from_utf8_lossy(&received[..header_end]).to_lowercase();
        let body_length = headers
            .lines()
            .find_map(|line| line.strip_prefix("content-length: "))
            .map_or(0, |value| value.trim().parse::<usize>().unwrap());
        while received.len() < header_end + body_length {
            let read = stream.read(&mut chunk).await.unwrap();
            assert!(read > 0, "the client closed before it finished the body");
            received.extend_from_slice(&chunk[..read]);
        }
        String::from_utf8(received).unwrap()
    }

    fn request_to(address: SocketAddr) -> Request<Bytes> {
        Request::builder()
            .method(Method::POST)
            .uri(format!("http://{address}/v1/order?symbol=PAIR"))
            .header("X-Api-Key", "key-1")
            .body(Bytes::from_static(b"quantity=1"))
            .unwrap()
    }

    #[tokio::test]
    async fn a_request_leaves_as_built_and_any_status_comes_back_as_an_answer() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let request = read_request(&mut stream).await;
            stream
                .write_all(
                    b"HTTP/1.1 418 I'm a teapot\r\nx-rate-used: 5\r\ncontent-length: 11\r\nconnection: close\r\n\r\nhello world",
                )
                .await
                .unwrap();
            request
        });
        let transport = ReqwestTransport::new().unwrap();

        let response = transport
            .send(&ENDPOINT, &|| Ok(request_to(address)))
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::IM_A_TEAPOT);
        assert_eq!(response.headers()["x-rate-used"], "5");
        assert_eq!(response.body(), &Bytes::from_static(b"hello world"));
        let request = server.await.unwrap();
        assert!(
            request.starts_with("POST /v1/order?symbol=PAIR HTTP/1.1\r\n"),
            "{request}"
        );
        assert!(
            request.to_lowercase().contains("x-api-key: key-1\r\n"),
            "{request}"
        );
        assert!(request.ends_with("\r\n\r\nquantity=1"), "{request}");
    }

    #[tokio::test]
    async fn a_redirect_is_returned_and_never_followed_and_build_runs_once() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let requests_seen = Arc::new(AtomicUsize::new(0));
        let server_count = Arc::clone(&requests_seen);
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                read_request(&mut stream).await;
                server_count.fetch_add(1, Ordering::SeqCst);
                stream
                    .write_all(
                        b"HTTP/1.1 307 Temporary Redirect\r\nlocation: /elsewhere\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
                    )
                    .await
                    .unwrap();
            }
        });
        let builds = AtomicUsize::new(0);
        let transport = ReqwestTransport::new().unwrap();

        let response = transport
            .send(&ENDPOINT, &|| {
                builds.fetch_add(1, Ordering::SeqCst);
                Ok(request_to(address))
            })
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::TEMPORARY_REDIRECT);
        assert_eq!(requests_seen.load(Ordering::SeqCst), 1);
        assert_eq!(builds.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_refused_connection_means_nothing_was_sent() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        drop(listener);
        let transport = ReqwestTransport::new().unwrap();

        let error = transport
            .send(&ENDPOINT, &|| {
                Ok(request_with_secret_query(&format!("http://{address}")))
            })
            .await
            .unwrap_err();

        assert!(matches!(error, TransportError::Connect { .. }), "{error:?}");
        assert_prints_no_query(&error);
    }

    #[tokio::test]
    async fn a_connection_dropped_after_the_request_was_read_leaves_the_fate_unknown() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            read_request(&mut stream).await;
        });
        let transport = ReqwestTransport::new().unwrap();

        let error = transport
            .send(&ENDPOINT, &|| {
                Ok(request_with_secret_query(&format!("http://{address}")))
            })
            .await
            .unwrap_err();

        assert!(
            matches!(error, TransportError::AfterSend { .. }),
            "{error:?}"
        );
        assert_prints_no_query(&error);
    }

    #[tokio::test]
    async fn an_answer_whose_body_is_cut_short_leaves_the_fate_unknown() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            read_request(&mut stream).await;
            stream
                .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 11\r\n\r\nhello")
                .await
                .unwrap();
        });
        let transport = ReqwestTransport::new().unwrap();

        let error = transport
            .send(&ENDPOINT, &|| {
                Ok(request_with_secret_query(&format!("http://{address}")))
            })
            .await
            .unwrap_err();

        assert!(
            matches!(error, TransportError::AfterSend { .. }),
            "{error:?}"
        );
        assert_prints_no_query(&error);
    }

    /// The clock is paused, so the ten seconds pass at once. The server reads the whole request
    /// and never answers. Without a timeout the call would wait for ever, and the outer limit of
    /// the test turns that into a failure.
    #[tokio::test(start_paused = true)]
    async fn an_answer_that_does_not_come_ends_the_call_after_ten_seconds_as_a_failure_after_the_send()
     {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            read_request(&mut stream).await;
            std::future::pending::<()>().await;
        });
        let transport = ReqwestTransport::new().unwrap();
        let started = tokio::time::Instant::now();

        let outcome = tokio::time::timeout(
            Duration::from_secs(60),
            transport.send(&ENDPOINT, &|| Ok(request_to(address))),
        )
        .await;

        let error = outcome
            .expect("the call is still waiting after 60 seconds")
            .unwrap_err();
        assert!(
            matches!(error, TransportError::AfterSend { .. }),
            "{error:?}"
        );
        assert_eq!(started.elapsed(), Duration::from_secs(10));
    }

    #[tokio::test]
    async fn a_failed_build_is_a_build_error() {
        let transport = ReqwestTransport::new().unwrap();

        let error = transport
            .send(&ENDPOINT, &|| Err(SignError::new("no key")))
            .await
            .unwrap_err();

        assert!(matches!(error, TransportError::Build(_)), "{error:?}");
    }

    #[tokio::test]
    async fn a_request_without_an_address_is_a_build_error() {
        let transport = ReqwestTransport::new().unwrap();

        let error = transport
            .send(&ENDPOINT, &|| {
                Ok(Request::builder()
                    .uri("/v1/order")
                    .body(Bytes::new())
                    .unwrap())
            })
            .await
            .unwrap_err();

        assert!(matches!(error, TransportError::Build(_)), "{error:?}");
    }

    #[tokio::test]
    async fn a_request_that_reqwest_refuses_to_send_is_a_build_error_and_not_a_send_failure() {
        let transport = ReqwestTransport::new().unwrap();

        let error = transport
            .send(&ENDPOINT, &|| {
                Ok(request_with_secret_query("ftp://127.0.0.1"))
            })
            .await
            .unwrap_err();

        assert!(matches!(error, TransportError::Build(_)), "{error:?}");
        assert_prints_no_query(&error);
    }
}

#[cfg(not(feature = "reqwest"))]
#[test]
#[should_panic(expected = "No rustls crypto provider is configured")]
fn the_provider_less_feature_links_no_tls_provider() {
    let _ = hfat_core::ReqwestTransport::new();
}
