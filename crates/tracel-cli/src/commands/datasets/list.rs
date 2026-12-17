use std::io;

use clap::Args;
use tracel_client::console::dataset::response::DatasetResponse;

use crate::command::{Command, Effect, Project};
use crate::console::{listed_page, page_request};
use crate::context::CliContext;
use crate::ui::{Human, Listed, Paging, Render, Table};

/// List the project's datasets
#[derive(Args, Debug)]
pub struct ListDatasets {
    #[command(flatten)]
    pub paging: Paging,
}

impl Command for ListDatasets {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str =
        "The datasets, as the Tracel Console describes them, in `items` with their `total`.";
    type Scope = Project;
    type Output = Listed<DatasetResponse>;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let page = self.paging.page();
        let console = project.connect(context)?;
        let answer = console.ask(|client, project| {
            client.query_datasets(&project.namespace, &project.name, page_request(page))
        })?;
        Ok(listed_page(answer, page, "datasets")?)
    }
}

impl Render for Listed<DatasetResponse> {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["NAME", "DESCRIPTION"])
            .shrink("DESCRIPTION")
            .rows(self.items.iter().map(|dataset| {
                [
                    dataset.name.clone(),
                    dataset.description.clone().unwrap_or_default(),
                ]
            }))
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(self.tally(["dataset", "datasets"], "No datasets in this project yet."))
    }
}
