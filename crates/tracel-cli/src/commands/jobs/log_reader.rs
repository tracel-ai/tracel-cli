use std::io::{self, Write};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tracel_client::WebSocketClient;
use tracel_client::console::job::request::JobLogCursor;
use tracel_client::console::job::response::{JobLogLine, JobLogResponse, JobLogStreamMessage};
use tracel_client::websocket::WebSocketError;

use super::get::read_job;
use super::resource::job;
use super::status::FinalStatus;
use crate::console::{LogPage, LogPosition, LogReader, Numbered, ProjectConsole};
use crate::ui::{Human, Render};

/// How many lines one read asks for, unless it is for the last ones.
const PAGE_LINES: u32 = 1_000;

/// How long to wait before asking again a stream that has nothing new.
const STREAM_PAUSE: Duration = Duration::from_millis(100);

/// Reads the log of a job, whose lines are numbered from 0. Its stream sends new lines
/// until it fails.
pub struct JobLogReader<'a> {
    console: &'a ProjectConsole<'a>,
    num: i32,
    ended: Option<FinalStatus>,
    stream: Option<WebSocketClient>,
}

/// How a job whose log was followed ended.
#[derive(Serialize)]
pub struct JobEnd {
    pub status: FinalStatus,
}

impl<'a> JobLogReader<'a> {
    pub fn new(console: &'a ProjectConsole<'a>, num: i32) -> Self {
        Self {
            console,
            num,
            ended: None,
            stream: None,
        }
    }
}

impl LogReader for JobLogReader<'_> {
    type Line = JobLogLine;
    type End = JobEnd;

    fn read(&mut self, at: LogPosition) -> anyhow::Result<LogPage<JobLogLine>> {
        let (cursor, limit_lines) = page_at(at);
        let page = self.console.ask_about(job(self.num), |client, project| {
            client.get_job_logs(
                &project.namespace,
                &project.name,
                self.num,
                cursor,
                Some(limit_lines),
            )
        })?;
        Ok(LogPage {
            has_newer: has_newer(at, &page),
            lines: page.lines,
        })
    }

    fn refresh(&mut self) -> anyhow::Result<()> {
        let job = read_job(self.console, self.num)?;
        self.ended = FinalStatus::from_status(&job.status);
        Ok(())
    }

    fn end(&self) -> Option<JobEnd> {
        self.ended.map(|status| JobEnd { status })
    }

    /// Without a stream, following reads the log alone.
    fn open_stream(&mut self) -> anyhow::Result<()> {
        self.stream = self.console.ask(|client, project| {
            Ok(client
                .open_job_log_websocket(&project.namespace, &project.name, self.num)
                .ok())
        })?;
        Ok(())
    }

    fn receive(&mut self, within: Duration) -> Vec<JobLogLine> {
        let Some(stream) = self.stream.as_mut() else {
            thread::sleep(within);
            return Vec::new();
        };
        match stream.receive::<JobLogStreamMessage>() {
            Ok(Some(JobLogStreamMessage::Lines(lines))) => return lines,
            Ok(None) => thread::sleep(STREAM_PAUSE.min(within)),
            Err(WebSocketError::SerializationError(_)) => {}
            Err(_) => self.stream = None,
        }
        Vec::new()
    }
}

/// Where the page at `position` is asked for, and how many lines. The first page is the
/// lines before number [`PAGE_LINES`].
fn page_at(position: LogPosition) -> (JobLogCursor, u32) {
    match position {
        LogPosition::Last(lines) => (JobLogCursor::Last, lines),
        LogPosition::First => (JobLogCursor::Before(u64::from(PAGE_LINES)), PAGE_LINES),
        LogPosition::After(line) => (JobLogCursor::After(line), PAGE_LINES),
    }
}

/// Whether lines newer than those of `page`, read at `position`, may be waiting. The page
/// says whether there are more in the direction it was read, which is backwards except
/// after a line.
fn has_newer(position: LogPosition, page: &JobLogResponse) -> bool {
    match position {
        LogPosition::Last(_) => false,
        LogPosition::First => !page.lines.is_empty(),
        LogPosition::After(_) => page.has_more,
    }
}

impl Numbered for JobLogLine {
    fn number(&self) -> u64 {
        self.seq
    }
}

impl Render for JobLogLine {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        writeln!(out, "{}", self.message)
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::job::response::JobLogStream;

    use super::*;

    fn page(numbers: std::ops::Range<u64>, has_more: bool) -> JobLogResponse {
        let line = |seq| JobLogLine {
            seq,
            stream: JobLogStream::Stdout,
            emitted_at: "2026-10-15T12:00:00.000Z".into(),
            message: format!("epoch {seq}"),
        };
        JobLogResponse {
            lines: numbers.map(line).collect(),
            has_more,
        }
    }

    #[test]
    fn given_the_first_line_when_asking_for_its_page_then_every_number_before_the_page_size_fits() {
        let (cursor, limit_lines) = page_at(LogPosition::First);

        assert_eq!(cursor, JobLogCursor::Before(u64::from(limit_lines)));
    }

    #[rstest]
    #[case::the_last_lines_with_older_ones(LogPosition::Last(10), page(15..25, true), false)]
    #[case::a_first_page_with_lines(LogPosition::First, page(0..3, false), true)]
    #[case::an_empty_log(LogPosition::First, page(0..0, false), false)]
    #[case::a_full_page_after_a_line(LogPosition::After(2), page(3..1003, true), true)]
    #[case::the_newest_lines_after_a_line(LogPosition::After(2), page(3..5, false), false)]
    fn given_a_page_when_asking_whether_newer_lines_may_wait_then_it_depends_on_where_it_was_read(
        #[case] position: LogPosition,
        #[case] page: JobLogResponse,
        #[case] expected: bool,
    ) {
        let newer = has_newer(position, &page);

        assert_eq!(newer, expected);
    }
}
