use std::thread;
use std::time::Duration;

use serde::Serialize;

use super::{LogPage, LogPosition, Numbered};
use crate::ui::Render;

/// Reads the log of one thing on the Tracel Console, such as a job.
pub trait LogReader {
    type Line: Numbered + Render;
    /// What is said once no more lines can come, such as how the job ended.
    type End: Serialize;

    fn read(&mut self, at: LogPosition) -> anyhow::Result<LogPage<Self::Line>>;

    /// Find out whether more lines can still come. It comes before reading the lines, so
    /// the ones read after the end are complete. A log whose pages say it themselves has
    /// nothing to find out.
    fn refresh(&mut self) -> anyhow::Result<()> {
        Ok(())
    }

    /// The end, or `None` while more lines can still come, as last found out.
    fn end(&self) -> Option<Self::End>;

    /// Ask for new lines as they are written, for [`receive`](Self::receive). A log
    /// without a stream is only read.
    fn open_stream(&mut self) -> anyhow::Result<()> {
        Ok(())
    }

    /// Wait at most `within` for new lines. Without a stream none arrive, so by default it
    /// only waits, and reading finds them.
    fn receive(&mut self, within: Duration) -> Vec<Self::Line> {
        thread::sleep(within);
        Vec::new()
    }
}
