//! The time range of a log, as the flags of `logs` write it.

use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use tracel_client::console::metabolic::MetabolicLogQuery;

use crate::error::{CliError, ErrorKind};

/// How far before its end a range starts unless a flag says where.
const DEFAULT_RANGE: TimeDelta = TimeDelta::hours(1);

/// The time range a log is read in, both ends included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
}

impl Window {
    /// The range the flags ask for at `now`. It ends at `to`, else now, and starts at `from`,
    /// else an hour before its end.
    pub fn of(
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Result<Self, CliError> {
        let to = to.unwrap_or(now);
        let from = from.unwrap_or(to - DEFAULT_RANGE);
        if from > to {
            return Err(CliError::new(
                ErrorKind::Usage,
                format!(
                    "The range ends before it starts: it starts at {} and ends at {}.",
                    from.to_rfc3339_opts(SecondsFormat::Secs, true),
                    to.to_rfc3339_opts(SecondsFormat::Secs, true)
                ),
            )
            .with_hint("Move --from earlier, or --to later."));
        }
        Ok(Self { from, to })
    }

    /// The question for the newest `lines` of the range, kept to the lines of `node` when it
    /// is given by name.
    pub fn query(self, node: Option<String>, lines: u32) -> MetabolicLogQuery {
        MetabolicLogQuery {
            from: rfc_3339(self.from),
            to: rfc_3339(self.to),
            limit: lines,
            offset: 0,
            node,
        }
    }
}

/// The time that `value` writes in RFC 3339.
pub fn parse_time(value: &str) -> Result<DateTime<Utc>, String> {
    DateTime::parse_from_rfc3339(value)
        .map(|time| time.to_utc())
        .map_err(|_| {
            format!("'{value}' is not a time: write it in RFC 3339, such as 2026-12-10T10:00:00Z")
        })
}

/// `time` as RFC 3339 in UTC, to the precision it holds.
fn rfc_3339(time: DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::AutoSi, true)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn at(text: &str) -> DateTime<Utc> {
        parse_time(text).unwrap()
    }

    fn now() -> DateTime<Utc> {
        at("2026-12-10T12:00:00Z")
    }

    #[rstest]
    #[case::nothing(None, None, "2026-12-10T11:00:00Z", "2026-12-10T12:00:00Z")]
    #[case::from(
        Some("2026-12-10T10:00:00Z"),
        None,
        "2026-12-10T10:00:00Z",
        "2026-12-10T12:00:00Z"
    )]
    #[case::from_and_to(
        Some("2026-12-10T10:00:00Z"),
        Some("2026-12-10T10:30:00Z"),
        "2026-12-10T10:00:00Z",
        "2026-12-10T10:30:00Z"
    )]
    #[case::to_alone_an_hour_before_it(
        None,
        Some("2026-12-10T10:30:00Z"),
        "2026-12-10T09:30:00Z",
        "2026-12-10T10:30:00Z"
    )]
    fn given_flags_when_choosing_the_range_then_it_ends_at_to_or_now_and_starts_at_from_or_an_hour_before_its_end(
        #[case] from: Option<&str>,
        #[case] to: Option<&str>,
        #[case] starts: &str,
        #[case] ends: &str,
    ) {
        let window = Window::of(from.map(at), to.map(at), now());

        assert_eq!(
            window.unwrap(),
            Window {
                from: at(starts),
                to: at(ends)
            }
        );
    }

    #[rstest]
    #[case::from_after_now(Some("2026-12-10T13:00:00Z"), None)]
    #[case::from_after_to(Some("2026-12-10T10:00:00Z"), Some("2026-12-10T09:00:00Z"))]
    fn given_a_range_that_ends_before_it_starts_when_choosing_it_then_it_is_a_usage_error(
        #[case] from: Option<&str>,
        #[case] to: Option<&str>,
    ) {
        let window = Window::of(from.map(at), to.map(at), now());

        assert_eq!(window.unwrap_err().kind, ErrorKind::Usage);
    }

    #[rstest]
    #[case::in_utc("2026-12-10T10:00:00Z", "2026-12-10T10:00:00Z")]
    #[case::with_an_offset("2026-12-10T05:00:00-05:00", "2026-12-10T10:00:00Z")]
    fn given_a_time_in_rfc_3339_when_reading_it_then_it_is_that_instant_in_utc(
        #[case] value: &str,
        #[case] expected: &str,
    ) {
        let time = parse_time(value).unwrap();

        assert_eq!(time, DateTime::parse_from_rfc3339(expected).unwrap());
    }

    #[rstest]
    #[case::a_day("2026-12-10")]
    #[case::a_time_of_day("10:00")]
    #[case::a_word("yesterday")]
    fn given_something_that_is_not_a_time_when_reading_it_then_the_error_names_it(
        #[case] value: &str,
    ) {
        let error = parse_time(value).unwrap_err();

        assert!(error.contains(&format!("'{value}'")), "{error}");
    }

    #[rstest]
    #[case::whole_seconds("2026-12-10T10:00:00Z", "2026-12-10T10:00:00Z")]
    #[case::milliseconds("2026-12-10T10:00:00.250Z", "2026-12-10T10:00:00.250Z")]
    #[case::nanoseconds("2026-12-10T10:00:00.123456789Z", "2026-12-10T10:00:00.123456789Z")]
    fn given_a_time_when_writing_it_for_the_tracel_console_then_it_keeps_its_precision(
        #[case] time: &str,
        #[case] expected: &str,
    ) {
        let written = rfc_3339(at(time));

        assert_eq!(written, expected);
    }
}
