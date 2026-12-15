use std::io::{self, Write};

use serde::Serialize;
use tracel_client::console::experiment::request::ExperimentLogQueryRequest;
use tracel_client::console::experiment::response::{
    ExperimentLogItemResponse, ExperimentLogQueryResponse, LogLevelResponse,
};

use super::resource::experiment;
use crate::console::{LogPage, LogPosition, LogReader, Numbered, ProjectConsole};
use crate::ui::{Human, Render, log_time};

/// The sequence number the entries of a log come after, to be read from its first entry.
const BEFORE_FIRST_ENTRY: u64 = 0;

/// Reads the log of an experiment, whose entries carry a sequence number. It has no
/// stream: each page says whether the experiment still runs.
pub struct ExperimentLogReader<'a> {
    console: &'a ProjectConsole<'a>,
    num: i32,
    filters: ExperimentLogQueryRequest,
    finished: bool,
}

/// What an experiment whose log was followed ended on.
#[derive(Serialize)]
pub struct ExperimentEnd {
    pub running: bool,
}

impl<'a> ExperimentLogReader<'a> {
    /// Read the entries `filters` ask for, `filters.limit` at a time.
    pub fn new(
        console: &'a ProjectConsole<'a>,
        num: i32,
        filters: ExperimentLogQueryRequest,
    ) -> Self {
        Self {
            console,
            num,
            filters,
            finished: false,
        }
    }
}

impl LogReader for ExperimentLogReader<'_> {
    type Line = ExperimentLogItemResponse;
    type End = ExperimentEnd;

    fn read(&mut self, at: LogPosition) -> anyhow::Result<LogPage<ExperimentLogItemResponse>> {
        let (after, last) = page_at(at);
        let request = ExperimentLogQueryRequest {
            after,
            limit: last.or(self.filters.limit),
            ..self.filters.clone()
        };
        let page = self.console.find(experiment(self.num), |client, project| {
            client.query_experiment_logs(&project.namespace, &project.name, self.num, request)
        })?;
        anyhow::ensure!(
            !stalled(after, &page),
            "The Tracel Console sent more log entries without a new sequence."
        );
        self.finished = is_finished(after, &page);
        Ok(LogPage {
            has_newer: has_newer(after, &page),
            lines: oldest_first(page.items),
        })
    }

    fn end(&self) -> Option<ExperimentEnd> {
        self.finished.then_some(ExperimentEnd { running: false })
    }
}

/// Where the page at `position` goes after, and how many of the last entries it holds when
/// it is for those. The first entries are the ones after [`BEFORE_FIRST_ENTRY`].
fn page_at(position: LogPosition) -> (Option<u64>, Option<u32>) {
    match position {
        LogPosition::Last(entries) => (None, Some(entries)),
        LogPosition::First => (Some(BEFORE_FIRST_ENTRY), None),
        LogPosition::After(seq) => (Some(seq), None),
    }
}

/// Whether entries newer than those of `page`, read after `after`, may be waiting. The page
/// says whether it has more in the direction it was read, which is forwards after an
/// entry. The newest entries have nothing newer.
fn has_newer(after: Option<u64>, page: &ExperimentLogQueryResponse) -> bool {
    after.is_some() && page.has_more
}

/// Whether the experiment `page` was read from can't write more entries: it no longer runs,
/// and no newer entries wait.
fn is_finished(after: Option<u64>, page: &ExperimentLogQueryResponse) -> bool {
    !page.running && !has_newer(after, page)
}

/// The entries in the order they were written, which a page doesn't promise.
fn oldest_first(mut entries: Vec<ExperimentLogItemResponse>) -> Vec<ExperimentLogItemResponse> {
    entries.sort_by_key(|entry| entry.seq);
    entries
}

/// Whether `page`, read after `after`, says it has more entries and holds none past it, so
/// that reading on would never move.
fn stalled(after: Option<u64>, page: &ExperimentLogQueryResponse) -> bool {
    after.is_some_and(|after| {
        has_newer(Some(after), page) && page.items.iter().all(|entry| entry.seq <= after)
    })
}

impl Numbered for ExperimentLogItemResponse {
    fn number(&self) -> u64 {
        self.seq
    }
}

impl Render for ExperimentLogItemResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        let level = match self.log_level {
            LogLevelResponse::Trace => "trace",
            LogLevelResponse::Debug => "debug",
            LogLevelResponse::Info => "info",
            LogLevelResponse::Warn => "warn",
            LogLevelResponse::Error => "error",
        };
        let message = self.message.replace(['\r', '\n'], " ");
        writeln!(out, "{} {level} {message}", log_time(&self.timestamp))
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::json;

    use super::*;
    use crate::test_support::plain;

    fn entry(seq: u64, message: &str) -> ExperimentLogItemResponse {
        ExperimentLogItemResponse {
            seq,
            log_level: LogLevelResponse::Warn,
            timestamp: "2026-10-07T00:00:00Z".into(),
            message: message.into(),
            metadata: json!({}),
        }
    }

    fn page(seqs: std::ops::Range<u64>, has_more: bool) -> ExperimentLogQueryResponse {
        ExperimentLogQueryResponse {
            running: true,
            items: seqs.map(|seq| entry(seq, "epoch")).collect(),
            has_more,
            next_cursor: None,
            total: 0,
        }
    }

    #[rstest]
    #[case::running(true, Some(2), false, false)]
    #[case::stopped_with_newer_entries_waiting(false, Some(2), true, false)]
    #[case::stopped_with_nothing_newer(false, Some(2), false, true)]
    #[case::stopped_after_reading_the_last_entries_which_have_older_ones(false, None, true, true)]
    fn given_a_page_when_asking_whether_the_log_is_finished_then_the_experiment_stopped_and_no_newer_entries_wait(
        #[case] running: bool,
        #[case] after: Option<u64>,
        #[case] has_more: bool,
        #[case] expected: bool,
    ) {
        let page = ExperimentLogQueryResponse {
            running,
            ..page(3..8, has_more)
        };

        let finished = is_finished(after, &page);

        assert_eq!(finished, expected);
    }

    #[test]
    fn given_entries_out_of_order_when_putting_the_oldest_first_then_they_follow_their_sequence() {
        let entries = vec![entry(9, "c"), entry(3, "a"), entry(5, "b")];

        let sorted = oldest_first(entries);

        let sequences: Vec<u64> = sorted.iter().map(|entry| entry.seq).collect();
        assert_eq!(sequences, [3, 5, 9]);
    }

    #[test]
    fn given_the_end_of_an_experiment_when_writing_it_as_json_then_it_says_it_no_longer_runs() {
        let end = ExperimentEnd { running: false };

        let json = serde_json::to_value(&end).unwrap();

        assert_eq!(json, json!({ "running": false }));
    }

    #[rstest]
    #[case::more_and_none_past_it(Some(7), page(3..8, true), true)]
    #[case::more_and_none_at_all(Some(7), page(0..0, true), true)]
    #[case::more_and_one_past_it(Some(7), page(7..9, true), false)]
    #[case::none_more(Some(7), page(3..8, false), false)]
    #[case::the_last_entries(None, page(3..8, true), false)]
    fn given_a_page_when_asking_whether_reading_on_would_not_move_then_it_has_more_and_nothing_past_the_cursor(
        #[case] after: Option<u64>,
        #[case] page: ExperimentLogQueryResponse,
        #[case] expected: bool,
    ) {
        let stalled = stalled(after, &page);

        assert_eq!(stalled, expected);
    }

    #[test]
    fn given_a_log_entry_when_writing_it_as_text_then_it_is_one_line_with_its_time_and_level() {
        let entry = entry(7, "loss\nspiked");

        let text = plain(&entry);

        assert_eq!(
            text,
            format!("{} warn loss spiked\n", log_time("2026-10-07T00:00:00Z"))
        );
    }
}
