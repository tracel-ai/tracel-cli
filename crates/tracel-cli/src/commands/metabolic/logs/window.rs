//! The time range of a log, as the flags of `logs` write it.

use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};

use crate::error::{CliError, ErrorKind};

/// How far back a log is read unless a flag says where to start.
const DEFAULT_RANGE: TimeDelta = TimeDelta::hours(1);

/// The units of an age, by the letter that writes them, with the seconds each holds.
const AGE_UNITS: [(char, i64); 5] = [
    ('s', 1),
    ('m', 60),
    ('h', 60 * 60),
    ('d', 24 * 60 * 60),
    ('w', 7 * 24 * 60 * 60),
];

/// The time range a log is read in, both ends included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
}

impl Window {
    /// The range the flags ask for at `now`. It ends at `to`, else now, and starts at `from`,
    /// else `since` before now, else an hour before its end.
    pub fn of(
        from: Option<DateTime<Utc>>,
        since: Option<TimeDelta>,
        to: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Result<Self, CliError> {
        let to = to.unwrap_or(now);
        let from = match (from, since) {
            (Some(from), _) => from,
            (None, Some(age)) => now - age,
            (None, None) => to - DEFAULT_RANGE,
        };
        if from > to {
            return Err(CliError::new(
                ErrorKind::Usage,
                format!(
                    "The range ends before it starts: it starts at {} and ends at {}.",
                    from.to_rfc3339_opts(SecondsFormat::Secs, true),
                    to.to_rfc3339_opts(SecondsFormat::Secs, true)
                ),
            )
            .with_hint("Move --from or --since earlier, or --to later."));
        }
        Ok(Self { from, to })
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

/// The age that `value` writes as a whole number and a unit: `s`, `m`, `h`, `d` or `w`.
pub fn parse_age(value: &str) -> Result<TimeDelta, String> {
    let wrong =
        || format!("'{value}' is not an age: write a number and a unit, such as 30m, 2h or 1d");
    let unit = value.chars().next_back().ok_or_else(wrong)?;
    let (_, seconds) = AGE_UNITS
        .iter()
        .find(|(letter, _)| *letter == unit)
        .ok_or_else(wrong)?;
    let count: i64 = value[..value.len() - unit.len_utf8()]
        .parse()
        .map_err(|_| wrong())?;
    count
        .checked_mul(*seconds)
        .and_then(TimeDelta::try_seconds)
        .filter(|age| *age > TimeDelta::zero())
        .ok_or_else(wrong)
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
    #[case::nothing(None, None, None, "2026-12-10T11:00:00Z", "2026-12-10T12:00:00Z")]
    #[case::since(
        None,
        Some("30m"),
        None,
        "2026-12-10T11:30:00Z",
        "2026-12-10T12:00:00Z"
    )]
    #[case::from(
        Some("2026-12-10T10:00:00Z"),
        None,
        None,
        "2026-12-10T10:00:00Z",
        "2026-12-10T12:00:00Z"
    )]
    #[case::from_and_to(
        Some("2026-12-10T10:00:00Z"),
        None,
        Some("2026-12-10T10:30:00Z"),
        "2026-12-10T10:00:00Z",
        "2026-12-10T10:30:00Z"
    )]
    #[case::to_alone_an_hour_before_it(
        None,
        None,
        Some("2026-12-10T10:30:00Z"),
        "2026-12-10T09:30:00Z",
        "2026-12-10T10:30:00Z"
    )]
    fn given_flags_when_choosing_the_range_then_it_ends_at_to_or_now_and_starts_where_they_say(
        #[case] from: Option<&str>,
        #[case] since: Option<&str>,
        #[case] to: Option<&str>,
        #[case] starts: &str,
        #[case] ends: &str,
    ) {
        let window = Window::of(
            from.map(at),
            since.map(|age| parse_age(age).unwrap()),
            to.map(at),
            now(),
        );

        assert_eq!(
            window.unwrap(),
            Window {
                from: at(starts),
                to: at(ends)
            }
        );
    }

    #[rstest]
    #[case::from_after_now(Some("2026-12-10T13:00:00Z"), None, None)]
    #[case::from_after_to(Some("2026-12-10T10:00:00Z"), None, Some("2026-12-10T09:00:00Z"))]
    #[case::since_after_to(None, Some("30m"), Some("2026-12-10T10:00:00Z"))]
    fn given_a_range_that_ends_before_it_starts_when_choosing_it_then_it_is_a_usage_error(
        #[case] from: Option<&str>,
        #[case] since: Option<&str>,
        #[case] to: Option<&str>,
    ) {
        let window = Window::of(
            from.map(at),
            since.map(|age| parse_age(age).unwrap()),
            to.map(at),
            now(),
        );

        assert_eq!(window.unwrap_err().kind, ErrorKind::Usage);
    }

    #[rstest]
    #[case::seconds("45s", 45)]
    #[case::minutes("30m", 30 * 60)]
    #[case::hours("2h", 2 * 60 * 60)]
    #[case::days("1d", 24 * 60 * 60)]
    #[case::weeks("2w", 14 * 24 * 60 * 60)]
    fn given_an_age_when_reading_it_then_it_is_its_number_of_units(
        #[case] value: &str,
        #[case] seconds: i64,
    ) {
        let age = parse_age(value);

        assert_eq!(age, Ok(TimeDelta::seconds(seconds)));
    }

    #[rstest]
    #[case::no_unit("30")]
    #[case::no_number("m")]
    #[case::unknown_unit("30y")]
    #[case::fraction("1.5h")]
    #[case::nothing_at_all("0m")]
    #[case::negative("-5m")]
    #[case::too_many_to_count("99999999999999999w")]
    #[case::empty("")]
    fn given_something_that_is_not_an_age_when_reading_it_then_the_error_names_it(
        #[case] value: &str,
    ) {
        let error = parse_age(value).unwrap_err();

        assert!(error.contains(&format!("'{value}'")), "{error}");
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
}
