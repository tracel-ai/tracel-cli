use std::io;

use clap::Args;
use tracel_client::console::job::response::ProjectJobResponse;

use super::job_command::shown_command;
use crate::command::{Command, Effect, Project};
use crate::context::CliContext;
use crate::ui::{Human, Listed, Paging, Render, Table, when};

/// List the project's jobs, newest first
#[derive(Args, Debug)]
pub struct ListJobs {
    #[command(flatten)]
    pub paging: Paging,
}

impl Command for ListJobs {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str =
        "The jobs, as the Tracel Console describes them, in `items` with their `total`.";
    type Scope = Project;
    type Output = Listed<ProjectJobResponse>;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let console = project.connect(context)?;
        let listed =
            console.ask(|client, project| client.list_jobs(&project.namespace, &project.name))?;
        Ok(self.paging.cut(listed.jobs))
    }
}

impl Render for Listed<ProjectJobResponse> {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new([
            "JOB",
            "STATUS",
            "COMMAND",
            "CREATED AT",
            "STARTED AT",
            "COMPLETED AT",
        ])
        .shrink("COMMAND")
        .rows(self.items.iter().map(|job| {
            [
                job.job_num.to_string(),
                job.status.to_string(),
                shown_command(&job.job_command),
                when(&job.created_at),
                job.started_at.as_deref().map(when).unwrap_or_default(),
                job.completed_at.as_deref().map(when).unwrap_or_default(),
            ]
        }))
        .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(self.tally(["job", "jobs"], "No jobs in this project yet."))
    }
}
