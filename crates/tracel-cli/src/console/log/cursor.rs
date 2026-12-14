use super::{LogPosition, Numbered};

/// Where a log is read next: where its reading starts until a line is read, then after the
/// newest one.
pub struct LogCursor {
    next: LogPosition,
}

impl LogCursor {
    pub fn new(start: LogPosition) -> Self {
        Self { next: start }
    }

    pub fn position(&self) -> LogPosition {
        self.next
    }

    /// Move past `lines`, which were read at its position. A log still empty is read again
    /// from its first line.
    pub fn advance<L: Numbered>(&mut self, lines: &[L]) {
        self.next = match (lines.last(), self.next) {
            (Some(line), _) => LogPosition::After(line.number()),
            (None, LogPosition::Last(_)) => LogPosition::First,
            (None, position) => position,
        };
    }

    /// Take `lines`, which the log's stream sent, and return the ones that continue the log
    /// and whether one was skipped, so that the log has to be read at its position.
    pub fn take_live<'a, L: Numbered>(&mut self, lines: &'a [L]) -> (&'a [L], bool) {
        let LogPosition::After(newest) = self.next else {
            return (&[], !lines.is_empty());
        };
        let shown_before = lines
            .iter()
            .take_while(|line| line.number() <= newest)
            .count();
        let lines = &lines[shown_before..];
        let continued = lines
            .iter()
            .zip(newest + 1..)
            .take_while(|(line, number)| line.number() == *number)
            .count();
        let (continuing, after_gap) = lines.split_at(continued);
        self.advance(continuing);
        (continuing, !after_gap.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    impl Numbered for u64 {
        fn number(&self) -> u64 {
            *self
        }
    }

    fn cursor_after(newest: u64) -> LogCursor {
        LogCursor::new(LogPosition::After(newest))
    }

    #[rstest]
    #[case::last(LogPosition::Last(10))]
    #[case::first(LogPosition::First)]
    #[case::after(LogPosition::After(14))]
    fn given_a_page_with_lines_when_moving_past_it_then_reading_goes_on_after_the_newest(
        #[case] start: LogPosition,
    ) {
        let mut cursor = LogCursor::new(start);

        cursor.advance(&[15, 16, 17]);

        assert_eq!(cursor.position(), LogPosition::After(17));
    }

    #[rstest]
    #[case::last(LogPosition::Last(10))]
    #[case::first(LogPosition::First)]
    fn given_a_log_still_empty_when_moving_past_its_page_then_it_is_read_from_its_first_line(
        #[case] start: LogPosition,
    ) {
        let mut cursor = LogCursor::new(start);

        cursor.advance::<u64>(&[]);

        assert_eq!(cursor.position(), LogPosition::First);
    }

    #[test]
    fn given_lines_continuing_the_log_when_the_stream_sends_them_then_they_are_shown() {
        let mut cursor = cursor_after(2);

        let (shown, skipped) = cursor.take_live(&[3, 4, 5]);

        assert_eq!(shown, [3, 4, 5]);
        assert!(!skipped);
        assert_eq!(cursor.position(), LogPosition::After(5));
    }

    #[test]
    fn given_lines_already_shown_when_the_stream_sends_them_again_then_only_the_new_ones_are_shown()
    {
        let mut cursor = cursor_after(4);

        let (shown, skipped) = cursor.take_live(&[3, 4, 5, 6]);

        assert_eq!(shown, [5, 6]);
        assert!(!skipped);
    }

    #[test]
    fn given_a_skipped_line_when_the_stream_sends_the_next_ones_then_the_log_is_read_at_the_gap() {
        let mut cursor = cursor_after(2);

        let (shown, skipped) = cursor.take_live(&[3, 4, 6, 7]);

        assert_eq!(shown, [3, 4]);
        assert!(skipped);
        assert_eq!(cursor.position(), LogPosition::After(4));
    }

    #[test]
    fn given_no_line_read_yet_when_the_stream_sends_some_then_the_log_is_read_first() {
        let mut cursor = LogCursor::new(LogPosition::First);

        let (shown, skipped) = cursor.take_live(&[0, 1]);

        assert!(shown.is_empty());
        assert!(skipped);
    }

    #[rstest]
    #[case::no_line_read_yet(LogPosition::First)]
    #[case::some_read(LogPosition::After(4))]
    fn given_a_quiet_stream_when_it_sends_nothing_then_no_line_was_skipped(
        #[case] position: LogPosition,
    ) {
        let mut cursor = LogCursor::new(position);

        let (_, skipped) = cursor.take_live::<u64>(&[]);

        assert!(!skipped);
    }
}
