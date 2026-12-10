use std::io;

use clap::Args;
use tracel_client::console::dataset::request::QueryDatasetsRequest;
use tracel_client::console::dataset::response::DatasetListResponse;

use crate::command::{Command, Effect, Project};
use crate::commands::login::get_client_and_login_if_needed;
use crate::context::CliContext;
use crate::ui::{Human, Render, Table, list_summary};

/// List the project's datasets
#[derive(Args, Debug)]
pub struct ListDatasets {
    /// Show this page, counting from 0
    #[arg(long, value_name = "N")]
    pub page: Option<u32>,
    /// Show this many datasets per page
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..))]
    pub per_page: Option<u32>,
}

impl Command for ListDatasets {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = DatasetListResponse;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<DatasetListResponse> {
        let client = get_client_and_login_if_needed(context)?;
        let request = QueryDatasetsRequest {
            page: self.page,
            per_page: self.per_page,
        };
        Ok(client.query_datasets(&project.namespace, &project.name, request)?)
    }
}

impl Render for DatasetListResponse {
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
        Some(list_summary(
            self.items.len(),
            self.total_count,
            ["dataset", "datasets"],
            "No datasets in this project yet.",
        ))
    }
}
