use std::io;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use tracel_client::console::dataset::response::DatasetResponse;

use super::resource::dataset;
use crate::command::{Command, Effect, Project};
use crate::context::CliContext;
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
    const RETURNS: &'static str = "The dataset, as the Tracel Console describes it.";
    type Scope = Project;
    type Output = DatasetResponse;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<DatasetResponse> {
        let console = project.connect(context)?;
        console.find(dataset(&self.dataset), |client, project| {
            client.get_dataset(&project.namespace, &project.name, &self.dataset)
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
