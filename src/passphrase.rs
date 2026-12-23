//! The passphrase of an API key, for a venue that has one.

use std::fmt;

use secrecy::{ExposeSecret, SecretString};

/// The passphrase of an API key.
///
/// Some venues have the owner of an account set a passphrase when the key is created, and want
/// it on every request beside the API key and the signature. It is not the signing key:
/// [`Credentials::sign`](crate::Credentials::sign) does not use it. A venue client that needs it
/// takes it beside the [`Credentials`](crate::Credentials).
///
/// The text is held in a `secrecy` type, which clears it when it is dropped. `Debug` does not
/// print it, the type has no `Display`, and it is not `Clone`. A `&str` that you pass in stays
/// yours, and this crate cannot clear it.
///
/// # Examples
///
/// ```
/// use hfat_core::Passphrase;
///
/// let passphrase = Passphrase::new("my-passphrase");
/// assert_eq!(passphrase.expose_passphrase(), "my-passphrase");
/// assert!(!format!("{passphrase:?}").contains("my-passphrase"));
/// ```
pub struct Passphrase {
    text: SecretString,
}

impl Passphrase {
    /// Holds `passphrase` as a secret. The text is not checked or changed.
    #[must_use]
    pub fn new(passphrase: impl Into<SecretString>) -> Self {
        Self {
            text: passphrase.into(),
        }
    }

    /// The passphrase, in the form to write into the header the venue documents.
    ///
    /// The name says that this reads a secret. Do not log the result.
    #[must_use]
    pub fn expose_passphrase(&self) -> &str {
        self.text.expose_secret()
    }
}

impl fmt::Debug for Passphrase {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Passphrase").finish_non_exhaustive()
    }
}
