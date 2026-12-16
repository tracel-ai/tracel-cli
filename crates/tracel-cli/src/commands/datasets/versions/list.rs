use std::io;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use tracel_client::console::dataset::request::QueryDatasetVersionsRequest;
use tracel_client::console::dataset::response::{DatasetVersionResponse, SourceKindResponse};

use crate::command::{Command, Effect, Project};
use crate::commands::datasets::resource::dataset;
use crate::context::CliContext;
use crate::ui::{Human, Listed, Paging, Render, Table, when};

/// List a dataset's published versions
#[derive(Args, Debug)]
pub struct ListDatasetVersions {
    /// Dataset name
    #[arg(value_parser = NonEmptyStringValueParser::new())]
    pub dataset: String,
    #[command(flatten)]
    pub paging: Paging,
}

impl Command for ListDatasetVersions {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = Listed<DatasetVersionResponse>;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let request = QueryDatasetVersionsRequest {
            page: Some(self.paging.page),
            per_page: Some(self.paging.limit),
        };
        let console = project.connect(context)?;
        let listed = console.find(dataset(&self.dataset), |client, project| {
            client.query_dataset_versions(&project.namespace, &project.name, &self.dataset, request)
        })?;
        Ok(Listed::paged(
            listed.items,
            listed.total_count,
            self.paging.page(),
        ))
    }
}

impl Render for Listed<DatasetVersionResponse> {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["VERSION", "ITEMS", "SOURCE", "CREATED AT"])
            .rows(self.items.iter().map(|version| {
                let source = match version.source_kind {
                    SourceKindResponse::AnnotationSet => "annotation set",
                    SourceKindResponse::DirectUpload => "direct upload",
                };
                [
                    version.version.to_string(),
                    version.item_count.to_string(),
                    source.into(),
                    when(&version.created_at),
                ]
            }))
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(self.tally(["version", "versions"], "No published versions yet."))
    }
}
