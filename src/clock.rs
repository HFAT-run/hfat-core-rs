//! The time a venue client signs its requests with.
//!
//! A venue rejects a signed request whose timestamp is too far from the venue's own clock. A
//! venue crate therefore reads the time from a [`Clock`] each time it signs. The default
//! [`SyncedClock`] corrects the local clock by the offset to the venue's server time.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant, SystemTime};

/// The source of the timestamp of a signed request.
///
/// A user who runs their own time synchronisation implements this trait and gives the
/// implementation to the venue client.
pub trait Clock: Send + Sync {
    /// The current time, as the venue's clock should read it.
    fn now(&self) -> SystemTime;
}

impl<C: Clock + ?Sized> Clock for Arc<C> {
    fn now(&self) -> SystemTime {
        (**self).now()
    }
}

/// What one [`SyncedClock::sync`] measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ClockSync {
    /// The offset now applied: the venue's time minus the local time. A negative value means
    /// the local clock runs ahead of the venue.
    pub offset_microseconds: i64,
    /// How long the call for the server time took. The error of the offset is at most half of
    /// it, so a long round trip means a less exact offset.
    pub round_trip: Duration,
}

/// A [`Clock`] that reads the local clock and corrects it by the offset to the venue's server
/// time.
///
/// The offset is zero until the first [`sync`](Self::sync). The clock is `Sync`, so one
/// instance serves the venue client and a task that calls `sync` again from time to time.
/// Share it through an [`Arc`].
///
/// # Examples
///
/// ```
/// use std::time::{Duration, SystemTime};
/// use hfat_core::SyncedClock;
///
/// # async fn example() -> Result<(), std::convert::Infallible> {
/// let clock = SyncedClock::new();
/// // A venue crate reads the venue's server time here, for example from a `/time` endpoint.
/// let synced = clock
///     .sync(|| async { Ok::<_, std::convert::Infallible>(SystemTime::now() + Duration::from_secs(2)) })
///     .await?;
/// assert!(synced.offset_microseconds > 1_000_000);
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Default)]
pub struct SyncedClock {
    offset_microseconds: AtomicI64,
}

impl SyncedClock {
    /// A clock with offset zero.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The offset now applied, in microseconds.
    #[must_use]
    pub fn offset_microseconds(&self) -> i64 {
        self.offset_microseconds.load(Ordering::Relaxed)
    }

    /// Asks the venue for its time and applies the offset to the local clock.
    ///
    /// `server_time` is the venue crate's call. It returns the venue's current time. The
    /// local time of the answer is estimated as the midpoint of the call.
    ///
    /// When `server_time` fails, the offset stays as it was.
    ///
    /// # Errors
    ///
    /// The error of `server_time`, unchanged.
    pub async fn sync<F, Fut, E>(&self, server_time: F) -> Result<ClockSync, E>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<SystemTime, E>>,
    {
        let sent_at = SystemTime::now();
        let started = Instant::now();
        let server = server_time().await?;
        let round_trip = started.elapsed();
        let offset_microseconds = estimate_offset(sent_at, round_trip, server);
        self.offset_microseconds
            .store(offset_microseconds, Ordering::Relaxed);
        Ok(ClockSync {
            offset_microseconds,
            round_trip,
        })
    }
}

impl Clock for SyncedClock {
    /// The local time plus the offset. An offset that moves the time out of the range that
    /// [`SystemTime`] represents is not applied.
    fn now(&self) -> SystemTime {
        let local = SystemTime::now();
        let offset = self.offset_microseconds();
        let magnitude = Duration::from_micros(offset.unsigned_abs());
        let corrected = if offset >= 0 {
            local.checked_add(magnitude)
        } else {
            local.checked_sub(magnitude)
        };
        corrected.unwrap_or(local)
    }
}

/// The venue's time minus the local time, in microseconds, assuming the venue read its clock
/// at the midpoint of the round trip.
fn estimate_offset(sent_at: SystemTime, round_trip: Duration, server: SystemTime) -> i64 {
    let local_at_answer = sent_at + round_trip / 2;
    match server.duration_since(local_at_answer) {
        Ok(ahead) => saturating_microseconds(ahead),
        Err(error) => -saturating_microseconds(error.duration()),
    }
}

fn saturating_microseconds(duration: Duration) -> i64 {
    i64::try_from(duration.as_micros()).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn milliseconds_after_epoch(milliseconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_millis(milliseconds)
    }

    #[test]
    fn the_venue_is_assumed_to_have_read_its_clock_at_the_midpoint_of_the_round_trip() {
        let offset = estimate_offset(
            milliseconds_after_epoch(1_000_000),
            Duration::from_millis(200),
            milliseconds_after_epoch(1_000_400),
        );

        assert_eq!(offset, 300_000);
    }

    #[test]
    fn a_venue_clock_behind_the_local_clock_gives_a_negative_offset() {
        let offset = estimate_offset(
            milliseconds_after_epoch(1_000_000),
            Duration::from_millis(200),
            milliseconds_after_epoch(999_900),
        );

        assert_eq!(offset, -200_000);
    }

    #[tokio::test]
    async fn a_synced_clock_runs_ahead_by_the_offset_to_the_venue() {
        let clock = SyncedClock::new();
        let hour = Duration::from_secs(3600);
        let tolerance = Duration::from_secs(5);

        let synced = clock
            .sync(|| async {
                tokio::time::sleep(Duration::from_millis(20)).await;
                Ok::<_, ()>(SystemTime::now() + hour)
            })
            .await
            .unwrap();

        let ahead = clock.now().duration_since(SystemTime::now()).unwrap();
        assert!(
            ahead > hour.saturating_sub(tolerance) && ahead < hour + tolerance,
            "the clock runs {ahead:?} ahead"
        );
        assert_eq!(clock.offset_microseconds(), synced.offset_microseconds);
        assert!(synced.round_trip >= Duration::from_millis(20));
    }

    #[tokio::test]
    async fn a_failed_sync_leaves_the_offset_as_it_was() {
        let clock = SyncedClock::new();
        clock
            .sync(|| async { Ok::<_, ()>(SystemTime::now() + Duration::from_secs(60)) })
            .await
            .unwrap();
        let before = clock.offset_microseconds();

        let result = clock
            .sync(|| async { Err::<SystemTime, _>("no answer") })
            .await;

        assert_eq!(result, Err("no answer"));
        assert_eq!(clock.offset_microseconds(), before);
    }
}
