use std::time::Duration;

use serde::Serialize;

use crate::ui::Render;

/// Where a page of a log is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogPosition {
    /// At its last lines, at most this many.
    Last(u32),
    /// At its first line.
    First,
    /// After the line with this number.
    After(u64),
}

/// Numbered as the lines of a log are: in the order they were written, without a gap.
pub trait Numbered {
    fn number(&self) -> u64;
}

/// Lines of a log, in order.
pub struct LogPage<L> {
    pub lines: Vec<L>,
    /// Whether newer lines may already be waiting.
    pub has_newer: bool,
}

/// Reads the log of one thing on the Tracel Console, such as a job.
pub trait LogReader {
    type Line: Numbered + Render;
    /// What is said once no more lines can come, such as how the job ended.
    type End: Serialize;

    fn read(&mut self, at: LogPosition) -> anyhow::Result<LogPage<Self::Line>>;

    /// Find out whether more lines can still come. It comes before reading the lines, so
    /// the ones read after the end are complete.
    fn refresh(&mut self) -> anyhow::Result<()>;

    /// The end, or `None` while more lines can still come, as last found out.
    fn end(&self) -> Option<Self::End>;

    /// Ask for new lines as they are written, for [`receive`](Self::receive).
    fn open_stream(&mut self) -> anyhow::Result<()>;

    /// Wait at most `within` for new lines. Without a stream none arrive, and reading finds
    /// them.
    fn receive(&mut self, within: Duration) -> Vec<Self::Line>;
}
