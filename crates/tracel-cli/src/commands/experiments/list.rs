use std::io;

use clap::Args;
use tracel_client::console::experiment::request::ListExperimentsQuery;
use tracel_client::console::experiment::response::ExperimentDetailsResponse;

use super::status::status_name;
use crate::command::{Command, Effect, Project};
use crate::context::CliContext;
use crate::ui::{Human, Listed, Paging, Render, Table, when};

/// List the project's experiments
#[derive(Args, Debug)]
pub struct ListExperiments {
    #[command(flatten)]
    pub paging: Paging,
    /// Sort by a field, asc or desc; repeat for more
    #[arg(long, value_name = "FIELD[,asc|desc]")]
    pub sort: Vec<String>,
}

impl Command for ListExperiments {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = Listed<ExperimentDetailsResponse>;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let query = ListExperimentsQuery {
            page: Some(self.paging.page),
            limit: Some(self.paging.limit),
            sort: self.sort,
        };
        let console = project.connect(context)?;
        let listed = console.ask(|client, project| {
            client.get_project_experiments(&project.namespace, &project.name, query)
        })?;
        Ok(Listed::paged(
            listed.items,
            listed.total,
            self.paging.page(),
        ))
    }
}

impl Render for Listed<ExperimentDetailsResponse> {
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
        Some(self.tally(
            ["experiment", "experiments"],
            "No experiments in this project yet.",
        ))
    }
}
