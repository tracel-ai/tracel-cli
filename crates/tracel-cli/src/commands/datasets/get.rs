use std::io;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use tracel_client::console::dataset::response::DatasetResponse;

use crate::command::{Command, Effect, Project};
use crate::commands::login::get_client_and_login_if_needed;
use crate::context::CliContext;
use crate::helpers::{Resource, map_resource_error};
use crate::ui::{Details, Human, Render};

/// Show a dataset and its metadata
#[derive(Args, Debug)]
pub struct GetDataset {
    /// Dataset name
    #[arg(value_parser = NonEmptyStringValueParser::new())]
    pub dataset: String,
}

impl Command for GetDataset {
    const NAME: &'static str = "get";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = DatasetResponse;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<DatasetResponse> {
        let Project { namespace, name } = &project;
        get_client_and_login_if_needed(context)?
            .get_dataset(namespace, name, &self.dataset)
            .map_err(|error| {
                map_resource_error(error, namespace, name, Resource::Dataset(&self.dataset))
            })
    }
}

impl Render for DatasetResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Details::new()
            .field("Name", &self.name)
            .optional("Description", self.description.as_ref())
            .section("Metadata", &self.metadata)
            .write(out)
    }
}
