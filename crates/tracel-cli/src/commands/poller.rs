use std::thread;
use std::time::{Duration, Instant};

use crate::error::{ErrorKind, classify};

/// How many readings in a row may fail to reach the Tracel Console before a wait gives up.
const MOST_MISSED_READINGS: u32 = 12;

/// What a reading comes to.
#[derive(Debug, PartialEq, Eq)]
pub enum Reading<T> {
    /// There is nothing left to wait for.
    Settled(T),
    /// What is waited for is still under way, as read, to be waited for this long in all.
    Going(T, Option<Duration>),
}

/// Reads something every so often until it settles or the time to wait is spent.
pub struct Poller {
    interval: Duration,
    timeout: Option<Duration>,
}

impl Poller {
    pub fn new(interval: Duration, timeout: Option<Duration>) -> Self {
        Self { interval, timeout }
    }

    /// Read until a reading settles or the time it gives is spent, and return the last one. A
    /// reading that can't reach the Tracel Console is made again, and fails the wait once the
    /// time is spent or too many in a row did. Any other error fails it at once.
    pub fn poll<T>(
        &self,
        mut read: impl FnMut() -> anyhow::Result<Reading<T>>,
    ) -> anyhow::Result<T> {
        let started = Instant::now();
        let mut limit = self.timeout;
        let mut missed = 0;
        loop {
            let step = match read() {
                Ok(Reading::Settled(last)) => return Ok(last),
                Ok(Reading::Going(last, until)) => Ok((last, until)),
                Err(error) if classify(&error) == ErrorKind::Unavailable => Err(error),
                Err(error) => return Err(error),
            };
            missed = step.as_ref().map_or(missed + 1, |_| 0);
            limit = step.as_ref().map_or(limit, |(_, until)| *until);
            let left = limit.map(|limit| limit.saturating_sub(started.elapsed()));
            if left.is_some_and(|left| left.is_zero()) || missed >= MOST_MISSED_READINGS {
                return step.map(|(last, _)| last);
            }
            thread::sleep(left.map_or(self.interval, |left| self.interval.min(left)));
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::ClientError;

    use super::*;

    fn unreachable() -> anyhow::Error {
        ClientError::InternalServerError.into()
    }

    fn going(read: u32) -> anyhow::Result<Reading<u32>> {
        Ok(Reading::Going(read, None))
    }

    fn poller() -> Poller {
        Poller::new(Duration::ZERO, None)
    }

    #[test]
    fn given_readings_under_way_when_one_settles_then_it_is_returned() {
        let mut reads = 0;

        let last = poller().poll(|| {
            reads += 1;
            match reads {
                3 => Ok(Reading::Settled(reads)),
                _ => going(reads),
            }
        });

        assert_eq!(last.unwrap(), 3);
    }

    #[test]
    fn given_a_time_to_wait_that_is_spent_when_polling_then_the_last_reading_is_returned() {
        let last = poller().poll(|| Ok(Reading::Going(1, Some(Duration::ZERO))));

        assert_eq!(last.unwrap(), 1);
    }

    #[rstest]
    #[case::fewer_than_it_bears(MOST_MISSED_READINGS - 1, true)]
    #[case::as_many_as_it_bears(MOST_MISSED_READINGS, false)]
    fn given_readings_that_cannot_reach_the_console_when_polling_without_a_timeout_then_it_bears_only_so_many(
        #[case] failures: u32,
        #[case] settles: bool,
    ) {
        let mut reads = 0;

        let last = poller().poll(|| {
            reads += 1;
            match reads > failures {
                true => Ok(Reading::Settled(reads)),
                false => Err(unreachable()),
            }
        });

        assert_eq!(last.is_ok(), settles);
    }

    #[test]
    fn given_failures_between_readings_when_polling_then_only_those_in_a_row_count() {
        let mut reads = 0;

        let last = poller().poll(|| {
            reads += 1;
            match reads {
                100 => Ok(Reading::Settled(reads)),
                read if read % 2 == 0 => going(read),
                _ => Err(unreachable()),
            }
        });

        assert_eq!(last.unwrap(), 100);
    }

    #[test]
    fn given_a_time_to_wait_that_is_spent_when_a_reading_cannot_reach_the_console_then_it_fails() {
        let mut reads = 0;

        let last: anyhow::Result<u32> =
            Poller::new(Duration::ZERO, Some(Duration::ZERO)).poll(|| {
                reads += 1;
                Err(unreachable())
            });

        assert!(last.is_err());
        assert_eq!(reads, 1);
    }

    #[test]
    fn given_any_other_error_when_polling_then_it_fails_at_once() {
        let mut reads = 0;

        let last: anyhow::Result<u32> = poller().poll(|| {
            reads += 1;
            Err(ClientError::Unauthenticated.into())
        });

        assert!(last.is_err());
        assert_eq!(reads, 1);
    }
}
