use std::time::{Duration, Instant};

use super::cursor::LogCursor;
use super::event::LogEvent;
use super::{LogPosition, LogReader};
use crate::ui::Output;

/// How often a followed log is read again once its lines are caught up.
const READ_INTERVAL: Duration = Duration::from_secs(2);

/// Writes a log on stdout, one event per line: the lines it has, and those written while
/// it is followed.
pub struct LogFollower<'a, R> {
    reader: R,
    output: &'a Output,
    cursor: LogCursor,
}

impl<'a, R: LogReader> LogFollower<'a, R> {
    pub fn new(reader: R, output: &'a Output, start: LogPosition) -> Self {
        Self {
            reader,
            output,
            cursor: LogCursor::new(start),
        }
    }

    /// Write the lines after the newest one written, or from the start.
    pub fn catch_up(&mut self) -> anyhow::Result<()> {
        loop {
            let page = self.reader.read(self.cursor.position())?;
            self.cursor.advance(&page.lines);
            self.write(&page.lines)?;
            if !page.has_newer {
                return Ok(());
            }
        }
    }

    /// Write its lines until no more can come, then what it ended on, and return that.
    /// Between reads, its stream shows lines as soon as they are stored.
    pub fn follow(mut self) -> anyhow::Result<R::End> {
        self.read_again()?;
        if self.reader.end().is_none() {
            self.reader.open_stream()?;
        }
        loop {
            if let Some(end) = self.reader.end() {
                self.output.event(&LogEvent::<R::Line, _>::End(&end))?;
                return Ok(end);
            }
            self.receive_until(Instant::now() + READ_INTERVAL)?;
            self.read_again()?;
        }
    }

    fn read_again(&mut self) -> anyhow::Result<()> {
        self.reader.refresh()?;
        self.catch_up()
    }

    /// Write the lines that arrive before `next_read`.
    fn receive_until(&mut self, next_read: Instant) -> anyhow::Result<()> {
        loop {
            let left = next_read.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(());
            }
            let received = self.reader.receive(left);
            let (lines, skipped) = self.cursor.take_live(&received);
            self.write(lines)?;
            if skipped {
                self.catch_up()?;
            }
        }
    }

    fn write(&self, lines: &[R::Line]) -> anyhow::Result<()> {
        lines
            .iter()
            .try_for_each(|line| self.output.event(&LogEvent::<_, R::End>::Log(line)))
    }
}
