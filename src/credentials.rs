//! The API key and the signing key of one account, and the signatures they make.
//!
//! A venue crate builds the text that the venue wants signed, and [`Credentials::sign`] signs
//! it with the key type of the account. The venue says how to write the signature into the
//! request. [`Signature`] offers the two encodings that venues use. With the feature `hmac`,
//! `sha512_hex` gives the body hash that some venues put into the signed text.
//!
//! The keys are not readable after construction. The `Debug` output and the error texts of
//! this module carry no key material. The API key and the HMAC secret are held in `secrecy`
//! types. An RSA or Ed25519 private key is held in the type of its crate behind a wrapper that
//! prints nothing.
//!
//! # Key material in memory
//!
//! What is cleared:
//!
//! - The API key, the HMAC secret and a [`Passphrase`](crate::Passphrase) are cleared when they
//!   are dropped, by `secrecy`.
//! - AWS-LC clears an RSA key when the key is dropped, and the Ed25519 key type clears itself.
//! - The signing libraries leave copies of a key on the stack. The constructors of the RSA and
//!   Ed25519 keys and [`Credentials::sign`] run the code that touches the key in functions that
//!   are marked never to be inlined, and then overwrite a fixed amount of the stack below the
//!   caller. This is best effort: it works as far as the compiler keeps those functions apart and the
//!   signer uses no more stack than that.
//!
//! What is not cleared:
//!
//! - The API key is copied into a header on every request, and so is a passphrase. Each then
//!   passes through the transport and the HTTP and TLS libraries, and this crate cannot clear
//!   their buffers.
//! - A key that the program reads from an environment variable stays in the environment of the
//!   process until it ends, and on Linux in `/proc/<pid>/environ`. Removing the variable does
//!   not erase it. Read the key from a file instead, into a buffer that is cleared.
//! - The text that the caller passes in belongs to the caller. A PEM `&str` or a `String` is
//!   not cleared by this crate.
//!
//! Nothing here protects against a reader of the live process. The key is in memory in plain
//! form for as long as the credentials live. This crate does not encrypt it, lock it into
//! memory or exclude it from core dumps, and a debugger, a core dump or a swap file of the
//! process can contain the key.
//!
//! The clearing depends on the compiler and on the signing libraries that the build uses. The
//! check is a scan of the memory of the process for a fragment of the key. The scan ran on
//! Linux x86-64 with a release build only, and no test in this repository repeats it. The stack
//! overwrite is not checked on other systems.

use std::error::Error as StdError;
use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use secrecy::{ExposeSecret, SecretString};

use crate::SignError;

/// The number of bytes of stack space that is overwritten after code has handled a signing key.
///
/// The signing libraries use the stack for temporaries and leave copies of the key there.
/// The size is fixed. It is not derived from the stack use of the signers, so a signer that uses
/// more leaves the rest. A larger value costs a longer write on every signature.
const STACK_WIPE_BYTES: usize = 16_384;

/// The type of the signing key of an account.
///
/// A venue chooses the encoding of the signature from it. Which variants exist depends on the
/// features of this crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum KeyKind {
    /// A shared secret. The signature is an HMAC with SHA-256.
    #[cfg(feature = "hmac")]
    HmacSha256,
    /// A shared secret. The signature is an HMAC with SHA-512.
    #[cfg(feature = "hmac")]
    HmacSha512,
    /// An RSA private key of 2048 to 8192 bits. The signature is RSASSA-PKCS1-v1_5 with SHA-256.
    #[cfg(feature = "rsa")]
    Rsa,
    /// An Ed25519 private key. The signature is Ed25519 as RFC 8032 defines it.
    #[cfg(feature = "ed25519")]
    Ed25519,
}

/// The bytes of a signature, with the two encodings that venues use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    bytes: Vec<u8>,
}

impl Signature {
    /// The raw bytes of the signature.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The signature as lowercase hexadecimal text.
    #[must_use]
    pub fn to_hex(&self) -> String {
        lower_hex(&self.bytes)
    }

    /// The signature as base64 text with the standard alphabet and padding.
    #[must_use]
    pub fn to_base64(&self) -> String {
        STANDARD.encode(&self.bytes)
    }
}

/// The SHA-512 hash of `data` as lowercase hexadecimal text, 128 characters.
///
/// Some venues put the hash of the request body into the text that they want signed. Pass the
/// body exactly as the request sends it, and an empty slice for a request without a body.
///
/// # Examples
///
/// ```
/// // The hash of an empty body, as FIPS 180-4 gives it.
/// assert_eq!(
///     hfat_core::sha512_hex(b""),
///     "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce\
///      47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e",
/// );
/// ```
#[cfg(feature = "hmac")]
#[must_use]
pub fn sha512_hex(data: &[u8]) -> String {
    use sha2::Digest as _;

    lower_hex(&sha2::Sha512::digest(data))
}

fn lower_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    text
}

/// A private key could not be read.
///
/// The message names the expected format and the reason, and never repeats the key.
#[derive(Debug, thiserror::Error)]
#[error("the private key could not be read as {expected}: {source}")]
pub struct KeyError {
    expected: &'static str,
    source: Box<dyn StdError + Send + Sync>,
}

impl KeyError {
    #[cfg(any(feature = "rsa", feature = "ed25519"))]
    fn new(expected: &'static str, source: impl Into<Box<dyn StdError + Send + Sync>>) -> Self {
        Self {
            expected,
            source: source.into(),
        }
    }
}

/// A key that prints nothing. The `Debug` output of the key crates can include the key.
#[cfg(any(feature = "rsa", feature = "ed25519"))]
struct Redacted<K>(Box<K>);

#[cfg(any(feature = "rsa", feature = "ed25519"))]
impl<K> fmt::Debug for Redacted<K> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("<redacted>")
    }
}

enum SigningKey {
    #[cfg(feature = "hmac")]
    HmacSha256(SecretString),
    #[cfg(feature = "hmac")]
    HmacSha512(SecretString),
    #[cfg(feature = "rsa")]
    Rsa(Redacted<aws_lc_rs::signature::RsaKeyPair>),
    #[cfg(feature = "ed25519")]
    Ed25519(Redacted<ed25519_dalek::SigningKey>),
}

impl SigningKey {
    /// Signs `payload` and returns the raw bytes of the signature.
    ///
    /// - invariant: never inlined, so that the caller can overwrite the stack space that the
    ///   signing library used. An inlined copy would share the frame of its caller, and the
    ///   overwrite would start below the temporaries of the library.
    #[inline(never)]
    #[allow(
        clippy::unnecessary_wraps,
        reason = "only the HMAC and RSA signers can fail, and the signature is the same for every feature set"
    )]
    fn sign(&self, payload: &[u8]) -> Result<Vec<u8>, SignError> {
        let bytes = match self {
            #[cfg(feature = "hmac")]
            SigningKey::HmacSha256(secret) => {
                use hmac::{Hmac, KeyInit, Mac};

                let mut mac =
                    Hmac::<sha2::Sha256>::new_from_slice(secret.expose_secret().as_bytes())
                        .map_err(SignError::new)?;
                mac.update(payload);
                mac.finalize().into_bytes().to_vec()
            }
            #[cfg(feature = "hmac")]
            SigningKey::HmacSha512(secret) => {
                use hmac::{Hmac, KeyInit, Mac};

                let mut mac =
                    Hmac::<sha2::Sha512>::new_from_slice(secret.expose_secret().as_bytes())
                        .map_err(SignError::new)?;
                mac.update(payload);
                mac.finalize().into_bytes().to_vec()
            }
            #[cfg(feature = "rsa")]
            SigningKey::Rsa(Redacted(key)) => {
                use aws_lc_rs::rand::SystemRandom;
                use aws_lc_rs::signature::RSA_PKCS1_SHA256;

                let mut signature = vec![0_u8; key.public_modulus_len()];
                key.sign(
                    &RSA_PKCS1_SHA256,
                    &SystemRandom::new(),
                    payload,
                    &mut signature,
                )
                .map_err(SignError::new)?;
                signature
            }
            #[cfg(feature = "ed25519")]
            SigningKey::Ed25519(Redacted(key)) => {
                use ed25519_dalek::Signer;

                key.sign(payload).to_bytes().to_vec()
            }
        };
        Ok(bytes)
    }
}

/// Reads an RSA key from PKCS#8 PEM text.
///
/// - invariant: never inlined, so that the constructor can overwrite the stack space that the
///   PEM decoder and AWS-LC used.
/// - why: the key is boxed here. A key returned by value would leave a copy in the frame of the
///   caller, which the overwrite does not reach.
#[cfg(feature = "rsa")]
#[inline(never)]
fn read_rsa_key(pem: &str) -> Result<Box<aws_lc_rs::signature::RsaKeyPair>, KeyError> {
    use aws_lc_rs::signature::RsaKeyPair;
    use secrecy::{ExposeSecretMut, SecretSlice};

    const EXPECTED: &str = "an RSA key in PKCS#8 PEM form";

    let mut buffer = SecretSlice::from(vec![0_u8; pem.len()]);
    let (label, der) = pem_rfc7468::decode(pem.as_bytes(), buffer.expose_secret_mut())
        .map_err(|error| KeyError::new(EXPECTED, error))?;
    match label {
        "PRIVATE KEY" => {}
        "RSA PRIVATE KEY" => {
            return Err(KeyError::new(
                EXPECTED,
                "the PEM label is \"RSA PRIVATE KEY\", which marks a PKCS#1 key",
            ));
        }
        _ => {
            return Err(KeyError::new(
                EXPECTED,
                "the PEM label is not \"PRIVATE KEY\"",
            ));
        }
    }
    let key = RsaKeyPair::from_pkcs8(der).map_err(|error| KeyError::new(EXPECTED, error))?;
    Ok(Box::new(key))
}

/// Reads an Ed25519 key from PKCS#8 PEM text.
///
/// - invariant: never inlined, and the key is boxed, for the reasons at `read_rsa_key`, which exists only with the feature `rsa`.
#[cfg(feature = "ed25519")]
#[inline(never)]
fn read_ed25519_key(pem: &str) -> Result<Box<ed25519_dalek::SigningKey>, KeyError> {
    use ed25519_dalek::pkcs8::DecodePrivateKey;

    let key = ed25519_dalek::SigningKey::from_pkcs8_pem(pem)
        .map_err(|error| KeyError::new("an Ed25519 key in PKCS#8 PEM form", error))?;
    Ok(Box::new(key))
}

/// The API key and the signing key of one account.
///
/// Build it with the constructor of the key type the account uses. The venue client sends
/// [`expose_api_key`](Self::expose_api_key) in the header the venue documents, and signs with
/// [`sign`](Self::sign).
pub struct Credentials {
    api_key: SecretString,
    signing_key: SigningKey,
}

impl Credentials {
    /// Credentials for an account whose key is a shared secret, signed with HMAC and SHA-256.
    ///
    /// Use [`hmac_sha512`](Self::hmac_sha512) for a venue that signs with SHA-512.
    ///
    /// # Examples
    ///
    /// ```
    /// use hfat_core::Credentials;
    ///
    /// let credentials = Credentials::hmac_sha256("my-api-key", "my-secret-key");
    /// let signature = credentials.sign(b"method=GET&path=/orders&timestamp=1700000000")?;
    /// assert_eq!(signature.to_hex().len(), 64);
    /// # Ok::<(), hfat_core::SignError>(())
    /// ```
    #[cfg(feature = "hmac")]
    #[must_use]
    pub fn hmac_sha256(
        api_key: impl Into<SecretString>,
        secret_key: impl Into<SecretString>,
    ) -> Self {
        Self {
            api_key: api_key.into(),
            signing_key: SigningKey::HmacSha256(secret_key.into()),
        }
    }

    /// Credentials for an account whose key is a shared secret, signed with HMAC and SHA-512.
    ///
    /// The secret is held and cleared as [`hmac_sha256`](Self::hmac_sha256) holds and clears it.
    ///
    /// # Examples
    ///
    /// ```
    /// use hfat_core::Credentials;
    ///
    /// let credentials = Credentials::hmac_sha512("my-api-key", "my-secret-key");
    /// let signature = credentials.sign(b"method=GET&path=/orders&timestamp=1700000000")?;
    /// assert_eq!(signature.to_hex().len(), 128);
    /// # Ok::<(), hfat_core::SignError>(())
    /// ```
    #[cfg(feature = "hmac")]
    #[must_use]
    pub fn hmac_sha512(
        api_key: impl Into<SecretString>,
        secret_key: impl Into<SecretString>,
    ) -> Self {
        Self {
            api_key: api_key.into(),
            signing_key: SigningKey::HmacSha512(secret_key.into()),
        }
    }

    /// Credentials for an account whose key is an RSA private key in PKCS#8 form, written as
    /// PEM text (`-----BEGIN PRIVATE KEY-----`).
    ///
    /// The RSA signer is `aws-lc-rs`. It accepts keys of 2048 to 8192 bits and refuses every
    /// other size. The feature `rsa` links `aws-lc-rs` as a library and installs no TLS
    /// provider.
    ///
    /// - side effects: overwrites stack space below the caller, as the module documentation
    ///   describes.
    ///
    /// # Errors
    ///
    /// [`KeyError`]: the text is not a PKCS#8 PEM of an RSA key, or the key has fewer than 2048
    /// bits or more than 8192 bits. A PKCS#1 key (`-----BEGIN RSA PRIVATE KEY-----`) is
    /// refused.
    #[cfg(feature = "rsa")]
    pub fn rsa_from_pkcs8_pem(
        api_key: impl Into<SecretString>,
        pem: &str,
    ) -> Result<Self, KeyError> {
        let key = read_rsa_key(pem);
        zeroize::zeroize_stack::<STACK_WIPE_BYTES>();
        Ok(Self {
            api_key: api_key.into(),
            signing_key: SigningKey::Rsa(Redacted(key?)),
        })
    }

    /// Credentials for an account whose key is an Ed25519 private key in PKCS#8 form, written
    /// as PEM text (`-----BEGIN PRIVATE KEY-----`).
    ///
    /// - side effects: overwrites stack space below the caller, as the module documentation
    ///   describes.
    ///
    /// # Errors
    ///
    /// [`KeyError`]: the text is not a PKCS#8 PEM of an Ed25519 key.
    #[cfg(feature = "ed25519")]
    pub fn ed25519_from_pkcs8_pem(
        api_key: impl Into<SecretString>,
        pem: &str,
    ) -> Result<Self, KeyError> {
        let key = read_ed25519_key(pem);
        zeroize::zeroize_stack::<STACK_WIPE_BYTES>();
        Ok(Self {
            api_key: api_key.into(),
            signing_key: SigningKey::Ed25519(Redacted(key?)),
        })
    }

    /// The API key, in the form to write into the header the venue documents.
    ///
    /// The name says that this reads a secret. Do not log the result.
    #[must_use]
    pub fn expose_api_key(&self) -> &str {
        self.api_key.expose_secret()
    }

    /// The type of the signing key.
    #[must_use]
    pub fn key_kind(&self) -> KeyKind {
        match &self.signing_key {
            #[cfg(feature = "hmac")]
            SigningKey::HmacSha256(_) => KeyKind::HmacSha256,
            #[cfg(feature = "hmac")]
            SigningKey::HmacSha512(_) => KeyKind::HmacSha512,
            #[cfg(feature = "rsa")]
            SigningKey::Rsa(_) => KeyKind::Rsa,
            #[cfg(feature = "ed25519")]
            SigningKey::Ed25519(_) => KeyKind::Ed25519,
        }
    }

    /// Signs `payload` with the signing key.
    ///
    /// The payload is the exact text that the venue documents as the input of the signature.
    ///
    /// - side effects: overwrites stack space below the caller, as the module documentation
    ///   describes.
    ///
    /// # Errors
    ///
    /// [`SignError`]: the key cannot sign.
    pub fn sign(&self, payload: &[u8]) -> Result<Signature, SignError> {
        let bytes = self.signing_key.sign(payload);
        zeroize::zeroize_stack::<STACK_WIPE_BYTES>();
        Ok(Signature { bytes: bytes? })
    }
}

impl fmt::Debug for Credentials {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Credentials")
            .field("key_kind", &self.key_kind())
            .finish_non_exhaustive()
    }
}
