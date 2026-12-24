# hfat-core

[![CI status](https://github.com/HFAT-run/hfat-core-rs/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/HFAT-run/hfat-core-rs/actions/workflows/ci.yml) [![crates.io version](https://img.shields.io/crates/v/hfat-core)](https://crates.io/crates/hfat-core) [![docs.rs documentation](https://img.shields.io/docsrs/hfat-core)](https://docs.rs/hfat-core) [![dependency status](https://deps.rs/repo/github/HFAT-run/hfat-core-rs/status.svg)](https://deps.rs/repo/github/HFAT-run/hfat-core-rs) [![minimum Rust version 1.88](https://img.shields.io/badge/rustc-1.88%2B-blue)](https://github.com/HFAT-run/hfat-core-rs#minimum-supported-rust-version) [![unsafe forbidden](https://img.shields.io/badge/unsafe-forbidden-success)](https://github.com/rust-secure-code/safety-dance/) [![licence MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](https://github.com/HFAT-run/hfat-core-rs#licence)

Building blocks for Rust clients of crypto exchange REST APIs: a transport trait that signs every attempt again, errors that say whether a request may have executed, a clock synced to the exchange, and HMAC, RSA and Ed25519 signing.

`hfat-core` is unofficial: it is not made, endorsed or approved by any exchange. It is the venue-neutral base that a venue client is written on, for example [`hfat-gate`](https://github.com/HFAT-run/hfat-gate-rs). Every venue client has the same shape, so code that handles one handles all of them. Behind the feature `ws` it also holds what a WebSocket client is written on: the protocol and event types, the order book continuity check and a thin connection.

## Why this crate

- **A failed request says whether it took effect.** `Error::outcome` returns `NotSent`, `Rejected`, `Unknown` or `SucceededUnreadable`, so a program knows when it must read the state back before it sends an order again.
- **Every attempt is signed again.** A `Transport` gets a closure that builds and signs the request, and never a finished request. A retry therefore carries a fresh timestamp and a fresh signature.
- **You choose the HTTP client.** The boundary types are those of the `http` and `bytes` crates. `ReqwestTransport` ships, and a transport of your own is one method.
- **One type signs for every key kind.** `Credentials` signs with HMAC-SHA256, HMAC-SHA512, RSA or Ed25519, and clears the keys from memory when it is dropped.
- **No OpenSSL and no `unsafe`.** TLS is rustls, and the crate declares `#![forbid(unsafe_code)]`.
- **It is tested and in use.** The tests run with every feature and with the smaller sets, and compare the signatures with fixed values. HFAT runs this crate in its own production trading system, under `hfat-gate`.

## When to choose it, and when not

Choose it when:

- you write a Rust client for the REST API of an exchange, and want the signing, the clock, the errors and the reading of amounts done.
- you write one for its WebSocket, and want the connection, the events and the order book check done.
- you use a client of this family and write a `Transport` of your own, for retries, rate limiting or another HTTP client.

Choose something else when:

- you only want to call an exchange. Depend on the venue crate, for example `hfat-gate`, which re-exports this crate.
- you want one ready API for many exchanges. `ccxt` is the better choice there.
- you want a finished order book or a connection that reconnects by itself. This crate has neither.

## Install

```sh
cargo add hfat-core
cargo add tokio --features macros,rt-multi-thread
```

The examples in this README use `tokio` for the runtime.

TLS comes from one of two features. Both build `ReqwestTransport` on `reqwest` 0.13 with rustls:

- `reqwest` (default) uses the `aws-lc-rs` provider. It compiles C code when you build.
- `reqwest-no-provider` uses no provider, so your program installs one before it calls `ReqwestTransport::new`. That call panics when none is installed, even when your dependency graph compiles in a provider.

```rust
fn install_the_tls_provider() {
    rustls::crypto::ring::default_provider()
        .install_default()
        .expect("a TLS provider is already installed");
}
```

## Quick start

A client describes an endpoint, and gives the transport a closure that builds the request. This program reads the server time of Gate, which needs no key:

```rust,no_run
use hfat_core::bytes::Bytes;
use hfat_core::http::{Method, Request};
use hfat_core::{AuthKind, Endpoint, ReqwestTransport, SignError, Transport};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let endpoint = Endpoint::new("server time", Method::GET, "/api/v4/spot/time", AuthKind::Public);
    let build = || {
        Request::builder()
            .method(&endpoint.method)
            .uri(format!("https://api.gateio.ws{}", endpoint.path_template))
            .body(Bytes::new())
            .map_err(SignError::new)
    };

    let answer = ReqwestTransport::new()?.send(&endpoint, &build).await?;
    println!("{}: {}", answer.status(), String::from_utf8_lossy(answer.body()));
    Ok(())
}
```

A signed request needs the feature of its key type, here `hmac`. The closure reads the clock and signs, so each call of it gives a new timestamp and a new signature:

```sh
cargo add hfat-core --features hmac
```

```rust
use std::time::SystemTime;

use hfat_core::{Clock, Credentials, SignError, SyncedClock};

fn signature(credentials: &Credentials, clock: &SyncedClock) -> Result<String, SignError> {
    let since_epoch = clock
        .now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(SignError::new)?;
    let payload = format!("timestamp={}", since_epoch.as_millis());
    Ok(credentials.sign(payload.as_bytes())?.to_hex())
}

fn credentials(api_key: String, secret: String) -> Credentials {
    Credentials::hmac_sha256(api_key, secret)
}
```

## What you get

- **Every attempt signs again.** A client gives the transport a closure that builds and signs the request. A transport that retries calls the closure again on each attempt, so a retry carries a fresh timestamp and a fresh signature. The default transport sends each request once and never retries.
- **A failed call says whether it took effect.** `Error::outcome` returns `NotSent`, `Rejected`, `Unknown` or `SucceededUnreadable`. Whether to send again stays your decision.
- **Amounts are `Decimal`.** Prices and quantities are `rust_decimal::Decimal`.
- **A new value from the exchange does not break your program.** An enum keeps a token it does not know as text, and an unknown key in an answer is ignored.
- **No OpenSSL.** TLS is rustls. The dependency tree of every feature, on every target, holds neither `openssl-sys` nor `native-tls`.
- **No `unsafe` code.** `hfat-core` declares `#![forbid(unsafe_code)]`.
- **Keys are cleared from memory.** The API key and the HMAC secret are `secrecy` types, and every key type is cleared when it is dropped. The stack space used for signing is overwritten after each signature, as far as the compiler allows. Keys and secrets below states the limits.
- **No trading policy.** The crates do not retry, limit their rate, switch hosts or rewrite what you built. Those belong in the `Transport` you pass. A request that breaks a length limit that the exchange documents is refused before it is sent, with `Error::Limit`.

## What is in it

- `Transport` sends a request. The client passes a `BuildRequest` closure that builds and signs the request, and a transport that retries calls it again on every attempt. `ReqwestTransport` is the one that ships.
- `Endpoint` describes the endpoint being called, and `AuthKind` says whether it needs no key, a key, or a signature.
- `Response` carries the decoded data with the rate-limit facts of the venue.
- `WithRaw` is an element of a list answer with the JSON text that the venue sent for it, the bytes of the element in the body. A venue crate returns it from a method whose name ends in `_with_raw`, for a program that keeps the venue's own record of each element.
- `Error` carries every failure, and `Error::outcome` says whether the request can have taken effect.
- `Clock` and `SyncedClock` give the timestamp of a signed request.
- `Credentials` holds the API key and the signing key, and signs with the key type of the account.
- `Passphrase` holds the passphrase that some venues set on an API key. `Debug` does not print it.
- `Quantity` and `Price` wrap the two amounts of an order. A request that takes both in these types does not compile when a call swaps them. `Quantity::new` returns `NegativeQuantity` for a value with a minus sign, because the side of an order gives its direction, and it accepts zero.
- `lenient`, `unknown_token_enum!` and `unknown_code_enum!` read venue data without failing on a new value. `unknown_token_enum!` is for a value that the venue writes as text, and `unknown_code_enum!` for one that it writes as a number.
- `lenient::ExactAmount` keeps an amount that no `Decimal` holds, such as a limit of 32 integer digits, as the venue's text. The `Decimal` readers of `lenient` refuse a string with such a value and never round a string. A JSON number without quotes that has more than 28 decimal places is rounded to 28.

The boundary types are those of the `http` and `bytes` crates, which `hfat-core` re-exports, so a program that writes a `Transport` needs no dependency on them.

## WebSocket

The module `ws`, behind the feature `ws`, holds what every venue shares. No type of a WebSocket library is in a public signature. The feature `ws` alone gives the types and no socket. This line adds them with the default connector:

```sh
cargo add hfat-core --features ws-tungstenite
```

- `ws::Protocol` builds the handshake and the requests of one venue and reads its messages into a `ws::Event`. A venue crate implements it, and `ws::Login` when the venue has a login for the connection.
- `ws::Connection` sends the messages of a `Protocol` through a `ws::Socket`, which a `ws::Connector` opens. It does not reconnect, subscribe again, send a ping of its own or keep a book. A failure is a `ws::Error`, which is not `Error`.
- `ws::ContinuityCheck` says whether a change of an order book follows the last one. It holds no book.
- `ws::Field` and `ws::Batch` keep one value or one list element that cannot be read from failing its message.
- `ws::TungsteniteConnector`, behind the feature `ws-tungstenite`, is the default connector, on `tokio-tungstenite` and `rustls`. It has no timeout, uses no proxy and offers no compression. The library writes every message through the `log` crate at the level `trace`, a login included, so a program that collects that level leaves out the target `tungstenite`.

The README of [`hfat-gate`](https://github.com/HFAT-run/hfat-gate-rs) shows a program that uses them.

## Features

- `reqwest` (default): `ReqwestTransport`, with the `aws-lc-rs` TLS provider.
- `reqwest-no-provider`: `ReqwestTransport` without a TLS provider. The program installs one.
- `hmac`, `rsa`, `ed25519`: `Credentials` and `Signature` for that key type, and `Passphrase`. The feature `hmac` builds the constructor for an HMAC with SHA-256 and the one for an HMAC with SHA-512, and `sha512_hex`, the hash of a request body that some venues sign. None of them is a default.
- `ws`: the module `ws`. It adds no dependency.
- `ws-tungstenite`: `ws` with `TungsteniteConnector` and the `aws-lc-rs` TLS provider. `ws-tungstenite-no-provider` is the same without a provider, for a program that installs one.
- `strict-fields`: a value that a `ws::Field` cannot read fails its message. It is for a check that looks for changes of an exchange, and a program that reads live data leaves it off.

The feature `rsa` links `aws-lc-rs` as a library and installs no TLS provider, so it does not change which TLS provider `ReqwestTransport` has.

## Transport

A client opens no connection. It describes a call and gives a `Transport` a closure that builds and signs the request. `hfat_core::Transport` is the trait, and `ReqwestTransport` is the implementation that ships.

### Write your own

A transport is where retries, rate limiting and host switching belong. This one sends again once when the first attempt never connected. It calls the closure `build` on each attempt, so the second request carries a new timestamp and a new signature:

```rust
use hfat_core::bytes::Bytes;
use hfat_core::http;
use hfat_core::{BuildRequest, Endpoint, Transport, TransportError};

struct RetryOnConnect<T>(T);

impl<I: Send + Sync, T: Transport<I>> Transport<I> for RetryOnConnect<T> {
    async fn send(
        &self,
        endpoint: &Endpoint<I>,
        build: &BuildRequest<'_>,
    ) -> Result<http::Response<Bytes>, TransportError> {
        match self.0.send(endpoint, build).await {
            Err(TransportError::Connect { .. }) => self.0.send(endpoint, build).await,
            other => other,
        }
    }
}
```

`TransportError::Connect` means that no connection was made, so nothing was sent. `TransportError::AfterSend` means that the request may have left, so the exchange may have executed it.

### The default transport

`ReqwestTransport::new()` uses the defaults of `reqwest`: its connection pool, its proxy settings from the environment and its root certificates. It sets two things differently from a plain `reqwest::Client`:

- **It follows no redirect.** A 3xx answer comes back to you as it is. When `reqwest` follows a 307 or 308, it sends the same request again to the new address without calling the closure that signs it, and a 301 or 302 turns a POST into a GET. When the host changes, `reqwest` removes only a short list of standard credential headers, such as `Authorization` and `Cookie`. A custom API-key header would reach the other host.
- **It sets a timeout of 10 seconds** (`ReqwestTransport::DEFAULT_TIMEOUT`). `reqwest` sets none, so without it a request waits for an answer without a limit. The timeout covers the whole request, from the start of the connection to the end of the answer. A request that times out after it was sent may have taken effect, and `Error::outcome` returns `Unknown` for it. The transport does not retry the request. Retries and rate limiting stay in your own `Transport`.

To set another timeout, or anything else about the HTTP client, build the client yourself and pass it to `ReqwestTransport::from_client`. The client must come from the same `reqwest` version as this crate (0.13). A client from `reqwest::Client::builder()` follows up to ten redirects, so keep the redirect policy off:

```rust
use std::time::Duration;

use hfat_core::ReqwestTransport;
use reqwest::redirect::Policy;

fn transport_with_a_longer_timeout() -> Result<ReqwestTransport, reqwest::Error> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .redirect(Policy::none())
        .build()?;
    Ok(ReqwestTransport::from_client(client))
}
```

### Root certificates

The crate makes no decision about which certificate authorities to trust. `reqwest` takes its roots from the certificate store of the operating system. A machine without one, for example a minimal container image without CA certificates, has no root to trust. For that case, pass a client that trusts a bundled set of the Mozilla roots, here from the `webpki-root-certs` crate:

```rust
use hfat_core::ReqwestTransport;

fn transport_with_bundled_roots() -> Result<ReqwestTransport, reqwest::Error> {
    let certificates = webpki_root_certs::TLS_SERVER_ROOT_CERTS
        .iter()
        .map(|der| reqwest::Certificate::from_der(der.as_ref()))
        .collect::<Result<Vec<_>, _>>()?;
    let client = reqwest::Client::builder()
        .tls_certs_only(certificates)
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    Ok(ReqwestTransport::from_client(client))
}
```

`tls_certs_only` replaces every other source of trust, so a proxy that adds its own root certificate is not trusted.

## Clock

A signed request carries a timestamp, and the exchange refuses one that is too far from its own clock. Signing reads a `Clock` each time it signs, so a retry carries a new time. `SyncedClock` is the clock that ships. It reads the local clock and adds an offset to the exchange's server time:

- The offset is zero until you call `sync`, so a new `SyncedClock` reads the local clock. A venue client has a method that reads the server time and applies the offset to a `SyncedClock` that you hand it.
- Nothing syncs by itself. Call the method again from time to time, because a local clock drifts.
- `SyncedClock` is `Sync`. Share one through an `Arc`: one handle goes to the client, and a task that keeps the offset current holds another.

If you run your own time synchronisation, implement `Clock`:

```rust
use std::time::{Duration, SystemTime};

use hfat_core::Clock;

struct AheadOfTheLocalClock(Duration);

impl Clock for AheadOfTheLocalClock {
    fn now(&self) -> SystemTime {
        SystemTime::now() + self.0
    }
}
```

## Keys and secrets

`Credentials` holds the API key and the signing key of one account.

The feature `hmac` builds `Credentials::hmac_sha256` and `Credentials::hmac_sha512`, the feature `rsa` builds `Credentials::rsa_from_pkcs8_pem`, and the feature `ed25519` builds `Credentials::ed25519_from_pkcs8_pem`. An RSA key and an Ed25519 key are passed as PKCS#8 PEM text (`-----BEGIN PRIVATE KEY-----`), and an RSA key must have 2048 to 8192 bits. The RSA signer is `aws-lc-rs`.

An RSA or an Ed25519 private key differs from an HMAC secret in three ways:

- **It is not a `secrecy` type.** It is the key type of its signing library (`aws_lc_rs::signature::RsaKeyPair` or `ed25519_dalek::SigningKey`), because those types do not implement the `Zeroize` trait that `secrecy` needs. They sit in a wrapper whose `Debug` prints `<redacted>`. `ed25519_dalek::SigningKey` clears its memory on drop, and AWS-LC clears an RSA key. A test checks that no `Debug` text holds key material.
- **The constructors clear the stack too.** The RSA and Ed25519 constructors run the code that touches the key in functions that are never inlined, and then overwrite part of the stack below them, as `Credentials::sign` does.
- **The text you pass in is yours.** A PEM `&str` or a `String` that you pass to a constructor is not cleared by this crate. Read the PEM from a file.

What is protected, and what is not:

- **The API key and the HMAC secret** are `secrecy` types. Neither `Debug`, nor an error text, nor a log line of these crates can print them, and `secrecy` zeroes their memory when they are dropped.
- **The stack.** The signing libraries leave copies of a key on the stack. `Credentials::sign` runs the code that touches the key in functions that are never inlined, and then overwrites part of the stack below them. This works as far as the compiler allows, and nothing guarantees it.
- **The HTTP stack copies the API key.** Every request carries it in a header, and it passes through the transport and the HTTP and TLS libraries. This crate cannot clear their buffers.
- **A key read from an environment variable** stays in the environment of the process until it ends, and on Linux in `/proc/<pid>/environ`. Removing the variable does not erase it. Read the key from a file instead.
- **The limit:** the key is in process memory in plain form for as long as the credentials live. This crate does not encrypt it, lock it into memory or exclude it from core dumps. Nothing here protects against a reader of the live process, such as a debugger, a core dump or a swap file.
- **What was checked:** the clearing above was measured once on Linux x86-64, with a release build, by scanning the memory of the process for a fragment of the key. No test in this repository repeats the scan, and the stack overwrite is not checked on other systems.
- A request prints its API-key header as `Sensitive` in `Debug`.

## For AI coding assistants

Read this section before you write code with `hfat-core`. Every line is true of the code in this repository.

Do:

- **Depend on the venue crate when the program only calls that exchange.** It re-exports this crate, so the program needs no second dependency.
- **Call `build` again for every attempt of a `Transport`.** The request that an earlier call returned carries an old timestamp.
- **Return `TransportError::AfterSend` when you cannot tell whether the request left.** `TransportError::Connect` says that nothing was sent, and `Error::outcome` then returns `NotSent`.
- **Read `Error::outcome()` before you send a request again.** After `Unknown` or `SucceededUnreadable` the request can have taken effect, so read the state back first.
- **Read an amount of an answer with the readers of `lenient`.** They take an amount that the venue writes as text or as a number.
- **Enable `hmac`, `rsa` or `ed25519` before you use `Credentials`.** None of them is a default.
- **Call `ws::Connection::next` all the time,** and treat every order book as lost after a new connection.

Do not:

- **Do not expect a retry, a rate limiter or a host switch.** `ReqwestTransport` sends each request once, and `ws::Connection` never connects again.
- **Do not put an API key or a secret in source code, in an environment variable or in a log.**

## Minimum supported Rust version

Rust 1.88. It is the `rust-version` of `hfat-core`. Every crate of this family has the same floor, which is above the 1.85 of edition 2024 for two reasons. `hfat-gate` uses let chains, which are stable from 1.88. `ctutils` 0.4.4 and later fix RUSTSEC-2026-0385, a flaw that `digest` 0.11 brings into the signing path, and they need 1.87. The crate enables `missing_docs` and `clippy::pedantic`, and forbids `unsafe_code`.

## Changelog

The changes of each release are in [CHANGELOG.md](https://github.com/HFAT-run/hfat-core-rs/blob/main/CHANGELOG.md).

## Licence

Licensed under either of [Apache License, Version 2.0](https://github.com/HFAT-run/hfat-core-rs/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/HFAT-run/hfat-core-rs/blob/main/LICENSE-MIT), at your option.

## Disclaimer

These crates are unofficial. They are not made, endorsed or sponsored by any exchange, and an exchange name in them is a trademark of its owner, used only to say which exchange a crate talks to.

The software is provided as it is, without warranty of any kind. A crate that places orders places them with real money, and a defect, a change at the exchange or a misuse can lose money. The authors carry no liability for trading losses, lost funds, or orders that were rejected, duplicated or never sent. Start with small amounts, and read the code you depend on.
