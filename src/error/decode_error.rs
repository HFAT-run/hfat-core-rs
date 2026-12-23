//! [`DecodeError`], the reason why an answer body could not be decoded, written without any value
//! of the answer.

use std::error::Error as StdError;
use std::fmt;

use serde_json::error::Category;

/// Why the body of an answer could not be decoded, as [`Error::Decode`](crate::Error::Decode)
/// carries it.
///
/// Neither `Display` nor `Debug` prints any value of the answer. For an error of `serde_json` they
/// print what kind of failure it was, with its line and column. For a reason that the venue crate
/// states, they print that reason. A message of `serde_json` can quote a value of the body, for
/// example `invalid type: string "…", expected u64`, and an account answer can hold a balance, an
/// address or an API key.
///
/// [`decoder_error`](Self::decoder_error) returns the decoder's own error with its full message,
/// for a program that asks for it. [`source`](StdError::source) returns `None`, so a logger that
/// prints the chain of sources of an [`Error`](crate::Error) does not print that message either.
///
/// # Examples
///
/// ```
/// use hfat_core::DecodeError;
///
/// #[derive(Debug, serde::Deserialize)]
/// struct Balance {
///     free: u64,
/// }
///
/// let body = br#"{"free":"0.25 BTC"}"#;
/// let error = DecodeError::from(serde_json::from_slice::<Balance>(body).unwrap_err());
///
/// // Safe to log: the kind of failure and where it is, with no value of the body.
/// println!("{error}");
/// // The decoder's full message, which quotes "0.25 BTC".
/// if let Some(decoder_error) = error.decoder_error() {
///     println!("{decoder_error}");
/// }
/// ```
pub struct DecodeError {
    reason: Reason,
}

enum Reason {
    Json(serde_json::Error),
    Stated(&'static str),
}

impl DecodeError {
    /// The decoder's own error, with a message that can quote a value of the answer. `None` for a
    /// reason that the venue crate states.
    ///
    /// The error of `serde_json` is a `serde_json::Error`, and `downcast_ref` returns it.
    #[must_use]
    pub fn decoder_error(&self) -> Option<&(dyn StdError + Send + Sync + 'static)> {
        match &self.reason {
            Reason::Json(error) => Some(error),
            Reason::Stated(_) => None,
        }
    }
}

impl From<serde_json::Error> for DecodeError {
    fn from(error: serde_json::Error) -> Self {
        Self {
            reason: Reason::Json(error),
        }
    }
}

/// A reason that the venue crate states, for a body that it cannot read as an answer, for example
/// a body without the field that states the outcome. The text is `'static`, so it cannot hold a
/// value of the answer. There is no conversion from a `String` for that reason.
impl From<&'static str> for DecodeError {
    fn from(reason: &'static str) -> Self {
        Self {
            reason: Reason::Stated(reason),
        }
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.reason {
            Reason::Json(error) => {
                let kind = match error.classify() {
                    Category::Io => "the body could not be read",
                    Category::Syntax => "the body is not valid JSON",
                    Category::Eof => "the body ends before its JSON value does",
                    Category::Data => "the JSON does not fit the answer type",
                };
                if error.line() == 0 {
                    formatter.write_str(kind)
                } else {
                    write!(
                        formatter,
                        "{kind} at line {}, column {}",
                        error.line(),
                        error.column()
                    )
                }
            }
            Reason::Stated(reason) => formatter.write_str(reason),
        }
    }
}

impl fmt::Debug for DecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.reason {
            Reason::Json(error) => formatter
                .debug_struct("DecodeError")
                .field("category", &error.classify())
                .field("line", &error.line())
                .field("column", &error.column())
                .finish(),
            Reason::Stated(reason) => formatter
                .debug_struct("DecodeError")
                .field("reason", reason)
                .finish(),
        }
    }
}

impl StdError for DecodeError {}
