//! [`Batch`], the elements of one message, where one unreadable element does not cost the others.

use std::fmt;

use bytes::Bytes;
use serde::de::DeserializeOwned;
use serde_json::value::RawValue;

use super::Message;
use crate::DecodeError;

/// The elements of one message, each decoded alone, in the order of the message.
///
/// A venue can put several orders, fills or positions into one message. An element that cannot be
/// read is an `Err` at its place, and every other element is still there.
pub type Batch<T> = Vec<Result<T, UndecodableElement>>;

/// One element of a [`Batch`] that could not be read.
///
/// `Debug` prints the length of the text and not the text, because an account message can hold a
/// value that a log should not print.
#[derive(thiserror::Error)]
#[error("an element of the message could not be read: {source}")]
#[non_exhaustive]
pub struct UndecodableElement {
    /// The JSON text of the element, exactly as the venue sent it. It shares the memory of the
    /// message, so the message stays in memory as long as this value.
    pub raw: Bytes,
    /// Why the element could not be read. Its line and column count from the start of the element.
    pub source: DecodeError,
}

impl fmt::Debug for UndecodableElement {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("UndecodableElement")
            .field("raw", &format_args!("<{} bytes>", self.raw.len()))
            .field("source", &self.source)
            .finish()
    }
}

/// Not part of the public interface. A venue crate reads a list of `message` with it, element by
/// element.
///
/// `array` is the JSON text of the list, a part of `message`.
///
/// # Errors
///
/// `array` is not a JSON array. An element that cannot be read is an `Err` inside the batch.
#[doc(hidden)]
pub fn batch_from_json<T: DeserializeOwned>(
    message: &Message,
    array: &str,
) -> Result<Batch<T>, DecodeError> {
    let elements: Vec<&RawValue> = serde_json::from_str(array)?;
    Ok(elements
        .into_iter()
        .map(|element| {
            serde_json::from_str(element.get()).map_err(|source| UndecodableElement {
                raw: shared_part(message.as_bytes(), element.get().as_bytes()),
                source: source.into(),
            })
        })
        .collect())
}

fn shared_part(whole: &Bytes, part: &[u8]) -> Bytes {
    let is_inside = whole.as_ptr_range().start <= part.as_ptr_range().start
        && part.as_ptr_range().end <= whole.as_ptr_range().end;
    if is_inside {
        whole.slice_ref(part)
    } else {
        Bytes::copy_from_slice(part)
    }
}
