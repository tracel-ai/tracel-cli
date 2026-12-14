use super::log_reader::JobLogReader;
use super::status::{FinalStatus, require_completed};
use crate::console::{LogFollower, LogPosition, ProjectConsole};
use crate::ui::Output;

/// Write the log of job `num` from `start` until the job has finished, and return how it
/// ended.
pub fn follow_log(
    console: &ProjectConsole<'_>,
    output: &Output,
    num: i32,
    start: LogPosition,
) -> anyhow::Result<FinalStatus> {
    let end = LogFollower::new(JobLogReader::new(console, num), output, start).follow()?;
    Ok(end.status)
}

/// Write every line job `num`, queued just before, writes until it finishes, and fail
/// unless it completed.
pub fn follow_queued_job(
    console: &ProjectConsole<'_>,
    output: &Output,
    num: i32,
) -> anyhow::Result<()> {
    let status = follow_log(console, output, num, LogPosition::First)?;
    Ok(require_completed(num, status)?)
}
