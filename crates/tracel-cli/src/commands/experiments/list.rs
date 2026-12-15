use std::io;

use clap::Args;
use tracel_client::console::experiment::request::ListExperimentsQuery;
use tracel_client::console::experiment::response::ListExperimentsResponse;

use super::status::status_name;
use crate::command::{Command, Effect, Project};
use crate::context::CliContext;
use crate::ui::{Human, Render, Table, list_summary, when};

/// List the project's experiments
#[derive(Args, Debug)]
pub struct ListExperiments {
    /// Show this page, counting from 0
    #[arg(long, value_name = "N")]
    pub page: Option<u32>,
    /// Show at most this many experiments
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..))]
    pub limit: Option<u32>,
    /// Sort by a field, asc or desc; repeat for more
    #[arg(long, value_name = "FIELD[,asc|desc]")]
    pub sort: Vec<String>,
}

impl Command for ListExperiments {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = ListExperimentsResponse;

    fn run(
        self,
        project: Project,
        context: &CliContext,
    ) -> anyhow::Result<ListExperimentsResponse> {
        let query = ListExperimentsQuery {
            page: self.page,
            limit: self.limit,
            sort: self.sort,
        };
        let console = project.connect(context)?;
        console.ask(|client, project| {
            client.get_project_experiments(&project.namespace, &project.name, query)
        })
    }
}

impl Render for ListExperimentsResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["NUMBER", "NAME", "STATUS", "CREATED AT", "CREATED BY"])
            .shrink("NAME")
            .rows(self.items.iter().map(|experiment| {
                [
                    experiment.experiment_num.to_string(),
                    experiment.name.clone().unwrap_or_default(),
                    status_name(&experiment.status).to_string(),
                    when(&experiment.created_at),
                    experiment.created_by.username.clone(),
                ]
            }))
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(list_summary(
            self.items.len(),
            self.total,
            ["experiment", "experiments"],
            "No experiments in this project yet.",
        ))
    }
}
