use std::io;

use clap::Args;
use tracel_client::console::job::response::{ExecutionContextResponse, JobResponse};

use super::job_command::{job_invocation, shown_command};
use super::resource::job;
use super::status::state;
use crate::command::{Command, Effect, Project};
use crate::console::ProjectConsole;
use crate::context::CliContext;
use crate::ui::{Details, Human, Render, elapsed, short_digest, when};

/// Show a job
#[derive(Args, Debug)]
pub struct GetJob {
    /// Job number
    #[arg(value_parser = clap::value_parser!(i32).range(1..))]
    pub num: i32,
}

impl Command for GetJob {
    const NAME: &'static str = "get";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = "The job, as the Tracel Console describes it, with its `status`: `new`, `running`, `pending_cancellation`, `completed`, `failed` or `cancelled`.";
    type Scope = Project;
    type Output = JobResponse;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<JobResponse> {
        read_job(&project.connect(context)?, self.num)
    }
}

pub fn read_job(console: &ProjectConsole<'_>, num: i32) -> anyhow::Result<JobResponse> {
    console.find(job(num), |client, project| {
        client.get_job(&project.namespace, &project.name, num)
    })
}

impl Render for JobResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        let details = Details::new()
            .field("Command", shown_command(&self.job_command))
            .field("Code version", short_digest(&self.job_project_version));
        let details = match &self.execution_context {
            Some(ExecutionContextResponse::SelfManaged {
                compute_provider_name,
            }) => details.field(
                "Compute provider",
                format!("{compute_provider_name} (self-managed)"),
            ),
            None => details,
        }
        .optional("Ran", ran(self));
        match job_invocation(&self.job_command) {
            Some((_, input)) => details.section("Input", &input),
            None => details,
        }
        .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(state(self))
    }
}

/// Say when `job` started and for how long it ran, or has run so far.
fn ran(job: &JobResponse) -> Option<String> {
    let started = job.started_at.as_deref()?;
    let completed = job.completed_at.as_deref();
    let elapsed = elapsed(started, completed)?;
    let so_far = if completed.is_some() { "" } else { " so far" };
    Some(format!("{}, {elapsed}{so_far}", when(started)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracel_client::console::job::response::JobStatus;

    use crate::commands::jobs::sample::job;

    #[test]
    fn given_a_finished_job_when_saying_how_long_it_ran_then_it_is_from_its_start_to_its_end() {
        let ran = ran(&job(JobStatus::Completed));

        assert_eq!(
            ran,
            Some(format!("{}, 1 min 5 s", when("2026-10-13T15:02:00Z")))
        );
    }

    #[test]
    fn given_a_running_job_when_saying_how_long_it_ran_then_it_is_so_far() {
        let running = JobResponse {
            completed_at: None,
            ..job(JobStatus::Running)
        };

        let ran = ran(&running).unwrap();

        assert!(ran.ends_with(" so far"), "{ran}");
    }

    #[test]
    fn given_a_job_that_has_not_started_when_saying_how_long_it_ran_then_there_is_nothing_to_say() {
        let not_started = JobResponse {
            started_at: None,
            completed_at: None,
            ..job(JobStatus::New)
        };

        let ran = ran(&not_started);

        assert_eq!(ran, None);
    }
}
