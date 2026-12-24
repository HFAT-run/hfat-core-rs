//! The outcomes of `ws::ContinuityCheck` that its own example does not show. The example holds the
//! chain that starts at a REST book.

#![cfg(feature = "ws")]

use hfat_core::ws::{Continuity, ContinuityCheck, SequenceLink};

fn snapshot(last: i64) -> SequenceLink {
    SequenceLink::Snapshot { last: last.into() }
}

fn range(first: i64, last: i64) -> SequenceLink {
    SequenceLink::Range {
        first: first.into(),
        last: last.into(),
    }
}

fn follows(previous: i64, last: i64) -> SequenceLink {
    SequenceLink::Follows {
        previous: previous.into(),
        last: last.into(),
    }
}

fn gap(expected: i64, received: i64) -> Continuity {
    Continuity::Gap {
        expected: expected.into(),
        received: received.into(),
    }
}

#[test]
fn after_a_snapshot_of_the_channel_a_range_starts_at_the_next_id_and_overlaps_nothing() {
    let mut check = ContinuityCheck::new();
    assert_eq!(check.check(range(1, 2)), Continuity::NoBase);
    assert_eq!(check.check(snapshot(100)), Continuity::Snapshot);
    assert_eq!(check.check(range(101, 103)), Continuity::Chained);
    assert_eq!(check.check(range(103, 105)), gap(104, 103));

    assert_eq!(check.check(snapshot(50)), Continuity::Snapshot);
    assert_eq!(check.check(range(49, 50)), gap(51, 49));
}

#[test]
fn a_link_to_the_previous_id_holds_when_the_ids_repeat_or_go_down() {
    let mut check = ContinuityCheck::new();
    assert_eq!(check.check(snapshot(10)), Continuity::Snapshot);
    assert_eq!(check.check(follows(10, 15)), Continuity::Chained);
    assert_eq!(check.check(follows(15, 15)), Continuity::Chained);
    assert_eq!(check.check(follows(15, 3)), Continuity::Chained);
    assert_eq!(check.check(follows(3, 5)), Continuity::Chained);
    assert_eq!(check.check(follows(6, 7)), gap(5, 6));
    assert_eq!(check.last(), None);
}

#[test]
fn a_message_without_a_sequence_ends_the_chain() {
    let mut check = ContinuityCheck::new();
    assert_eq!(check.check(snapshot(10)), Continuity::Snapshot);
    assert_eq!(
        check.check(SequenceLink::Unstated),
        Continuity::NotApplicable
    );
    assert_eq!(check.check(follows(10, 11)), Continuity::NoBase);
}
