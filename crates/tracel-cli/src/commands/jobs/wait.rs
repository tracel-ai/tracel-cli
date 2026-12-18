use std::time::Duration;

use clap::Args;
use tracel_client::console::job::response::JobResponse;

use super::get::read_job;
use super::logs::ShowJobLogs;
use super::status::{FinalStatus, require_completed, state};
use crate::command::{Command, Effect, Project};
use crate::commands::{Poller, Reading};
use crate::console::ProjectConsole;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::{FlowResult, Layout, Progress};

/// Wait for a job to finish
///
/// It passes when the job has completed, and fails with `FAILED` when the job failed or was
/// cancelled, with a hint that reads its logs.
#[derive(Args, Debug)]
pub struct WaitForJob {
    /// Job number
    #[arg(value_parser = clap::value_parser!(i32).range(1..))]
    pub num: i32,
    /// Stop waiting after this many seconds
    #[arg(long, value_name = "SECONDS")]
    pub timeout: Option<u64>,
    /// Check the job every this many seconds
    #[arg(long, value_name = "SECONDS", default_value_t = 5, value_parser = clap::value_parser!(u64).range(1..))]
    pub interval: u64,
}

impl Command for WaitForJob {
    const NAME: &'static str = "wait";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str =
        "The job, as the Tracel Console describes it once the wait has ended.";
    type Scope = Project;
    type Output = FlowResult<JobResponse>;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Wait for job {}", self.num))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let console = project.connect(context)?;
        let spinner = context
            .terminal()
            .spinner(format!("Waiting for job {}", self.num));
        let job = Poller::new(Duration::from_secs(self.interval), self.timeout())
            .poll(|| self.read(&console, &spinner));
        spinner.clear();
        let job = job?;
        waited(&job, self.timeout, context)?;
        let summary = state(&job);
        Ok(FlowResult::new(job, summary))
    }
}

impl WaitForJob {
    fn timeout(&self) -> Option<Duration> {
        self.timeout.map(Duration::from_secs)
    }

    /// Read the job, which is settled once it has ended, and say on `spinner` how it is going.
    fn read(
        &self,
        console: &ProjectConsole<'_>,
        spinner: &Progress,
    ) -> anyhow::Result<Reading<JobResponse>> {
        let job = read_job(console, self.num)?;
        spinner.set_message(format!(
            "Waiting for job {}, which is {}",
            self.num, job.status
        ));
        let ended = FinalStatus::from_status(&job.status).is_some();
        Ok(match ended {
            true => Reading::Settled(job),
            false => Reading::Going(job, self.timeout()),
        })
    }
}

/// Decide what waiting for a job comes to, with `job` as last read: it passes when the job
/// completed, fails with `FAILED` when it failed or was cancelled, and with `TIMEOUT`
/// when it is still going after `timeout` seconds.
fn waited(job: &JobResponse, timeout: Option<u64>, context: &CliContext) -> Result<(), CliError> {
    let num = job.job_num;
    let num_argument = num.to_string();
    let Some(status) = FinalStatus::from_status(&job.status) else {
        return Err(CliError::new(
            ErrorKind::Timeout,
            format!(
                "Job {num} is still {} after {} seconds.",
                job.status,
                timeout.unwrap_or_default()
            ),
        )
        .with_hint(format!(
            "Wait for it again with `{}`.",
            context.command::<WaitForJob>(&[&num_argument])
        )));
    };
    require_completed(num, status).map_err(|error| {
        let logs = context.command::<ShowJobLogs>(&[&num_argument]);
        error.with_hint(format!("Read its logs with `{logs}`."))
    })
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use tracel_client::console::job::response::JobStatus;

    use crate::commands::jobs::sample::job;
    use crate::error::ErrorReport;
    use crate::test_support::context;

    fn hint(error: CliError) -> String {
        let error = anyhow::Error::new(error);
        ErrorReport::new(&error).hint.unwrap().to_string()
    }

    #[test]
    fn given_a_completed_job_when_waiting_for_it_then_the_wait_passes() {
        let waited = waited(&job(JobStatus::Completed), None, &context(&[]));

        assert!(waited.is_ok());
    }

    #[rstest]
    #[case::failed(JobStatus::Failed)]
    #[case::cancelled(JobStatus::Cancelled)]
    fn given_a_job_that_did_not_complete_when_waiting_for_it_then_the_wait_fails_saying_how_it_ended(
        #[case] status: JobStatus,
    ) {
        let error = waited(&job(status.clone()), None, &context(&[])).unwrap_err();

        assert_eq!(error.kind, ErrorKind::Failed);
        assert!(error.to_string().contains(&status.to_string()), "{error}");
    }

    #[test]
    fn given_a_failed_job_when_waiting_for_it_then_the_hint_points_at_its_logs_there() {
        let context = context(&["--project", "alice/demo"]);

        let error = waited(&job(JobStatus::Failed), None, &context).unwrap_err();

        let hint = hint(error);
        assert!(
            hint.contains("tracel jobs logs 14 --project alice/demo"),
            "{hint}"
        );
    }

    #[test]
    fn given_a_job_still_running_when_the_wait_times_out_then_it_is_a_timeout() {
        let error = waited(&job(JobStatus::Running), Some(60), &context(&[])).unwrap_err();

        assert_eq!(error.kind, ErrorKind::Timeout);
    }

    #[test]
    fn given_a_job_still_running_when_the_wait_times_out_then_the_hint_waits_for_it_again_there() {
        let context = context(&["--project", "alice/demo"]);

        let error = waited(&job(JobStatus::Running), Some(60), &context).unwrap_err();

        let hint = hint(error);
        assert!(
            hint.contains("tracel jobs wait 14 --project alice/demo"),
            "{hint}"
        );
    }
}
