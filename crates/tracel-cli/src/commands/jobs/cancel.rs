use clap::Args;
use tracel_client::ClientError;
use tracel_client::console::job::response::JobResponse;

use super::get::read_job;
use super::resource::job;
use super::status::FinalStatus;
use crate::command::{Command, Confirmation, Effect, Project, Question};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::{FlowResult, Layout};

/// Cancel a job
///
/// A job that has ended fails with `CONFLICT`. A running job stays `pending_cancellation` until
/// its compute provider stops it, so the job is read again once the cancellation was asked for.
#[derive(Args, Debug)]
#[command(mut_arg("yes", |yes| yes.help("Cancel without asking")))]
pub struct CancelJob {
    /// Job number
    #[arg(value_parser = clap::value_parser!(i32).range(1..))]
    pub num: i32,
    #[command(flatten)]
    pub confirmation: Confirmation,
}

impl Command for CancelJob {
    const NAME: &'static str = "cancel";
    const EFFECT: Effect = Effect::Destroy;
    const RETURNS: &'static str =
        "The job, as the Tracel Console describes it after the cancellation was asked for.";
    type Scope = Project;
    type Output = FlowResult<JobResponse>;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Cancel job {}", self.num))
    }

    /// The job is read again afterwards, since one that runs takes a while to stop.
    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let num = self.num;
        self.confirmation.ask(context.terminal(), question(num))?;
        let console = project.connect(context)?;
        console
            .find(job(num), |client, project| {
                client.cancel_job(&project.namespace, &project.name, num)
            })
            .map_err(|error| cancel_error(error, num))?;
        Ok(cancelled(read_job(&console, num)?))
    }
}

fn question(num: i32) -> Question {
    Question {
        text: "Cancel it? A running job is stopped.".into(),
        action: format!("Cancelling job {num}"),
        verb: "cancel",
        declined: format!("Job {num} was not cancelled."),
    }
}

/// Say why job `num` can't be cancelled when the Tracel Console refuses because it ended.
fn cancel_error(error: anyhow::Error, num: i32) -> anyhow::Error {
    match error.downcast_ref::<ClientError>() {
        Some(refused) if refused.is_conflict() => CliError::new(
            ErrorKind::Conflict,
            format!("Job {num} is no longer running, so it can't be cancelled."),
        )
        .into(),
        _ => error,
    }
}

/// The result of cancelling `job`, as read afterwards.
fn cancelled(job: JobResponse) -> FlowResult<JobResponse> {
    let num = job.job_num;
    let summary = match FinalStatus::from_status(&job.status) {
        Some(FinalStatus::Cancelled) => format!("Cancelled job {num}."),
        _ => format!("Job {num} is stopping."),
    };
    FlowResult::new(job, summary)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::ApiErrorCode;
    use tracel_client::console::job::response::JobStatus;

    use super::*;
    use crate::commands::jobs::sample;
    use crate::error::{ErrorReport, classify};
    use crate::test_support::{api_error, failure};

    #[test]
    fn given_no_terminal_and_no_yes_when_cancelling_a_job_then_it_needs_yes_before_a_login() {
        let error = failure(&["jobs", "cancel", "3", "--project", "alice/demo"]);

        assert_eq!(classify(&error), ErrorKind::ConfirmationRequired);
        assert!(ErrorReport::new(&error).hint.unwrap().contains("--yes"));
    }

    #[rstest]
    #[case::one_that_was_waiting(JobStatus::Cancelled, "Cancelled job 14")]
    #[case::one_still_stopping(JobStatus::PendingCancellation, "stopping")]
    fn given_a_cancelled_job_when_summing_it_up_then_it_says_whether_the_job_has_stopped(
        #[case] status: JobStatus,
        #[case] said: &str,
    ) {
        let result = cancelled(sample::job(status));

        assert!(result.summary.contains(said), "{}", result.summary);
    }

    #[test]
    fn given_a_job_that_ended_when_cancelling_it_is_refused_then_the_error_says_it_no_longer_runs()
    {
        let refused = api_error(409, ApiErrorCode::Unknown).into();

        let error = cancel_error(refused, 14);

        assert_eq!(classify(&error), ErrorKind::Conflict);
        assert!(error.to_string().contains("no longer running"), "{error}");
    }

    #[test]
    fn given_another_failure_when_cancelling_a_job_then_the_error_stays() {
        let error = cancel_error(ClientError::InternalServerError.into(), 14);

        assert!(error.is::<ClientError>(), "{error:?}");
    }
}
