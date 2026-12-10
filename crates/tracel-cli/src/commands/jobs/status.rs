use serde::Serialize;
use tracel_client::console::job::response::JobResponse;

use crate::error::{CliError, ErrorKind};

/// How a job ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FinalStatus {
    Completed,
    Failed,
    Cancelled,
}

impl FinalStatus {
    /// Read a job's status, or return `None` while it can still change.
    pub fn from_status(status: &str) -> Option<Self> {
        match status {
            "completed" => Some(Self::Completed),
            "failed" => Some(Self::Failed),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }
}

/// Say how `job` is going, or how it ended.
pub fn state(job: &JobResponse) -> String {
    let num = job.job_num;
    match (FinalStatus::from_status(&job.status), job.status.as_str()) {
        (Some(status), _) => ended(num, status),
        (None, "pending_cancellation") => format!("Job {num} is stopping."),
        (None, status) => format!("Job {num} is {status}."),
    }
}

/// Say how job `num` ended.
pub fn ended(num: i32, status: FinalStatus) -> String {
    match status {
        FinalStatus::Completed => format!("Job {num} completed."),
        FinalStatus::Failed => format!("Job {num} failed."),
        FinalStatus::Cancelled => format!("Job {num} was cancelled."),
    }
}

/// Fail with `JOB_FAILED` unless job `num`, which ended with `status`, completed.
pub fn require_completed(num: i32, status: FinalStatus) -> Result<(), CliError> {
    match status {
        FinalStatus::Completed => Ok(()),
        FinalStatus::Failed | FinalStatus::Cancelled => {
            Err(CliError::new(ErrorKind::JobFailed, ended(num, status)))
        }
    }
}
