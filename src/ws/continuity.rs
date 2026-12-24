//! [`ContinuityCheck`], which says whether the messages of one order book follow each other.

use std::fmt;

/// A sequence number of a venue. It holds every `u64` and every `i64`, because some venues send a
/// negative one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SequenceId(i128);

impl SequenceId {
    /// The number.
    #[must_use]
    pub const fn get(self) -> i128 {
        self.0
    }
}

impl From<u64> for SequenceId {
    fn from(id: u64) -> Self {
        Self(id.into())
    }
}

impl From<i64> for SequenceId {
    fn from(id: i64) -> Self {
        Self(id.into())
    }
}

impl fmt::Display for SequenceId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// How one order book message states its place in the sequence of its channel.
///
/// The type of the message in the venue crate returns it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SequenceLink {
    /// The message replaces the whole book.
    Snapshot {
        /// The id of the book.
        last: SequenceId,
    },
    /// The message covers a range of updates, and `first` is the last id of the message before it
    /// plus one.
    Range {
        /// The id of the first update.
        first: SequenceId,
        /// The id of the last update.
        last: SequenceId,
    },
    /// The message names the id of the message before it.
    Follows {
        /// The id of the message before it.
        previous: SequenceId,
        /// The id of this message. It can be lower than `previous`, because a venue can start its
        /// numbers again.
        last: SequenceId,
    },
    /// The message states no place in a sequence.
    Unstated,
}

/// What [`ContinuityCheck::check`] says about one message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Continuity {
    /// The message replaces the book, also in the middle of a session.
    Snapshot,
    /// The message follows the last one, also when it changes no level. Apply it.
    Chained,
    /// At least one message is missing. The book is wrong until the next snapshot or anchor.
    Gap {
        /// The id that the message should have named.
        expected: SequenceId,
        /// The id that it named.
        received: SequenceId,
    },
    /// The message is older than the book of [`ContinuityCheck::anchor`], which holds its changes.
    /// Discard it.
    BeforeAnchor,
    /// There is no book to follow: no snapshot and no anchor came yet, or a gap came after it.
    NoBase,
    /// The message states no sequence, so nothing is known about the messages before it.
    NotApplicable,
}

/// Follows the sequence of one order book of one channel and reports a missing message.
///
/// It holds no book. The program keeps one check beside each book, and starts a new one for a new
/// connection.
///
/// The chain starts with a snapshot of the channel, or with [`anchor`](Self::anchor) when the
/// program took the book from a REST answer. After a [`Continuity::Gap`] and after a
/// [`Continuity::NotApplicable`] the chain is gone, so each later change is
/// [`Continuity::NoBase`] until the next start. A program that misses one gap is therefore told
/// again.
///
/// # Examples
///
/// ```
/// use hfat_core::ws::{Continuity, ContinuityCheck, SequenceLink};
///
/// let range = |first: u64, last: u64| SequenceLink::Range {
///     first: first.into(),
///     last: last.into(),
/// };
/// let mut check = ContinuityCheck::new();
/// // The id of the book in a REST answer.
/// check.anchor(100_u64);
///
/// assert_eq!(check.check(range(98, 100)), Continuity::BeforeAnchor);
/// assert_eq!(check.check(range(99, 103)), Continuity::Chained);
/// assert_eq!(check.check(range(104, 104)), Continuity::Chained);
/// let gap = Continuity::Gap { expected: 105_u64.into(), received: 106_u64.into() };
/// assert_eq!(check.check(range(106, 107)), gap);
/// assert_eq!(check.check(range(108, 109)), Continuity::NoBase);
/// ```
#[derive(Debug, Clone, Default)]
pub struct ContinuityCheck {
    base: Option<Base>,
}

#[derive(Debug, Clone, Copy)]
struct Base {
    last: SequenceId,
    is_anchor: bool,
}

impl ContinuityCheck {
    /// A check with no book to follow yet.
    #[must_use]
    pub const fn new() -> Self {
        Self { base: None }
    }

    /// Starts the chain at a book that did not come from the channel, for example from a REST
    /// answer. `last` is the id of that book.
    ///
    /// The first [`SequenceLink::Range`] after it may begin before the id, as long as it does not
    /// end before it. A [`SequenceLink::Follows`] must name exactly this id.
    pub fn anchor(&mut self, last: impl Into<SequenceId>) {
        self.base = Some(Base {
            last: last.into(),
            is_anchor: true,
        });
    }

    /// The id that the next message must follow.
    ///
    /// - none: there is no book to follow, as in [`Continuity::NoBase`].
    #[must_use]
    pub fn last(&self) -> Option<SequenceId> {
        self.base.map(|base| base.last)
    }

    /// Compares one message with the chain and moves the chain. Pass every message of the book,
    /// in the order of arrival.
    ///
    /// - [`Continuity::Snapshot`]: a [`SequenceLink::Snapshot`]. The chain starts at it.
    /// - [`Continuity::Chained`]: the message follows the last one, or it is the first range after
    ///   an anchor and reaches past it.
    /// - [`Continuity::Gap`]: the message follows another id. The chain is gone.
    /// - [`Continuity::BeforeAnchor`]: a range after an anchor that ends at or before it. The
    ///   chain does not move.
    /// - [`Continuity::NoBase`]: a change without a chain.
    /// - [`Continuity::NotApplicable`]: a [`SequenceLink::Unstated`]. The chain is gone.
    #[must_use = "a gap means that the book is wrong until the next snapshot"]
    pub fn check(&mut self, link: SequenceLink) -> Continuity {
        let (outcome, last) = match (link, self.base) {
            (SequenceLink::Snapshot { last }, _) => (Continuity::Snapshot, Some(last)),
            (SequenceLink::Unstated, _) => (Continuity::NotApplicable, None),
            (SequenceLink::Follows { .. } | SequenceLink::Range { .. }, None) => {
                (Continuity::NoBase, None)
            }
            (SequenceLink::Follows { previous, last }, Some(base)) => {
                if previous == base.last {
                    (Continuity::Chained, Some(last))
                } else {
                    let gap = Continuity::Gap {
                        expected: base.last,
                        received: previous,
                    };
                    (gap, None)
                }
            }
            (SequenceLink::Range { first, last }, Some(base)) => {
                let expected = SequenceId(base.last.0 + 1);
                if base.is_anchor && last < expected {
                    return Continuity::BeforeAnchor;
                }
                if first == expected || (base.is_anchor && first < expected) {
                    (Continuity::Chained, Some(last))
                } else {
                    let gap = Continuity::Gap {
                        expected,
                        received: first,
                    };
                    (gap, None)
                }
            }
        };
        self.base = last.map(|last| Base {
            last,
            is_anchor: false,
        });
        outcome
    }
}
