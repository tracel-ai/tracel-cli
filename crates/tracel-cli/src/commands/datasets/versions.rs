use std::io;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use tracel_client::console::dataset::request::QueryDatasetVersionsRequest;
use tracel_client::console::dataset::response::{DatasetVersionListResponse, SourceKindResponse};

use crate::command::{Command, Effect, Project};
use crate::commands::login::get_client_and_login_if_needed;
use crate::context::CliContext;
use crate::helpers::{Resource, map_resource_error};
use crate::ui::{Human, Render, Table, list_summary, when};

/// List a dataset's published versions
#[derive(Args, Debug)]
pub struct ListDatasetVersions {
    /// Dataset name
    #[arg(value_parser = NonEmptyStringValueParser::new())]
    pub dataset: String,
    /// Show this page, counting from 0
    #[arg(long, value_name = "N")]
    pub page: Option<u32>,
    /// Show this many versions per page
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..))]
    pub per_page: Option<u32>,
}

impl Command for ListDatasetVersions {
    const NAME: &'static str = "versions";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = DatasetVersionListResponse;

    fn run(
        self,
        project: Project,
        context: &CliContext,
    ) -> anyhow::Result<DatasetVersionListResponse> {
        let Project { namespace, name } = &project;
        let request = QueryDatasetVersionsRequest {
            page: self.page,
            per_page: self.per_page,
        };
        get_client_and_login_if_needed(context)?
            .query_dataset_versions(namespace, name, &self.dataset, request)
            .map_err(|error| {
                map_resource_error(error, namespace, name, Resource::Dataset(&self.dataset))
            })
    }
}

impl Render for DatasetVersionListResponse {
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
        Some(list_summary(
            self.items.len(),
            self.total_count,
            ["version", "versions"],
            "No published versions yet.",
        ))
    }
}
