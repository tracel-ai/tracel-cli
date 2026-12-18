use chrono::{DateTime, SecondsFormat, Utc};
use tracel_client::console::metabolic::MetabolicLogQuery;

/// What a read of the log keeps to: the lines of a node, and of a program, by name.
#[derive(Clone, Debug, Default)]
pub struct LogFilter {
    pub node: Option<String>,
    pub program: Option<String>,
}

impl LogFilter {
    /// The question for `limit` lines of the range `from` to `to`, newest first, after the
    /// `offset` newest.
    pub fn query(
        &self,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
        limit: u32,
        offset: u32,
    ) -> MetabolicLogQuery {
        MetabolicLogQuery {
            from: rfc_3339(from),
            to: rfc_3339(to),
            limit,
            offset,
            node: self.node.clone(),
            program: self.program.clone(),
        }
    }
}

/// `time` as RFC 3339 in UTC, to the precision it holds.
pub fn rfc_3339(time: DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::AutoSi, true)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn at(text: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(text).unwrap().to_utc()
    }

    #[rstest]
    #[case::whole_seconds("2026-12-10T10:00:00Z", "2026-12-10T10:00:00Z")]
    #[case::milliseconds("2026-12-10T10:00:00.250Z", "2026-12-10T10:00:00.250Z")]
    #[case::nanoseconds("2026-12-10T10:00:00.123456789Z", "2026-12-10T10:00:00.123456789Z")]
    #[case::an_offset("2026-12-10T05:00:00-05:00", "2026-12-10T10:00:00Z")]
    fn given_a_time_when_writing_it_for_the_tracel_console_then_it_is_utc_and_keeps_its_precision(
        #[case] time: &str,
        #[case] expected: &str,
    ) {
        let written = rfc_3339(at(time));

        assert_eq!(written, expected);
    }
}
