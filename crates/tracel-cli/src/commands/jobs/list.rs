use std::io;

use clap::Args;
use tracel_client::console::job::response::ProjectJobsResponse;

use super::job_command::shown_command;
use crate::command::{Command, Effect, Project};
use crate::context::CliContext;
use crate::ui::{Human, Render, Table, list_summary, when};

/// List the project's jobs, newest first
#[derive(Args, Debug)]
pub struct ListJobs;

impl Command for ListJobs {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = ProjectJobsResponse;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<ProjectJobsResponse> {
        let console = project.connect(context)?;
        console.ask(|client, project| client.list_jobs(&project.namespace, &project.name))
    }
}

impl Render for ProjectJobsResponse {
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
        .rows(self.jobs.iter().map(|job| {
            [
                job.job_num.to_string(),
                job.status.clone(),
                shown_command(&job.job_command),
                when(&job.created_at),
                job.started_at.as_deref().map(when).unwrap_or_default(),
                job.completed_at.as_deref().map(when).unwrap_or_default(),
            ]
        }))
        .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(list_summary(
            self.jobs.len(),
            self.jobs.len() as u64,
            ["job", "jobs"],
            "No jobs in this project yet.",
        ))
    }
}
