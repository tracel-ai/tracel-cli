use std::io;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use tracel_client::console::model_collection::response::ModelCollectionResponse;

use super::resource::collection;
use crate::command::{Command, Effect, Project};
use crate::console::ProjectConsole;
use crate::context::CliContext;
use crate::ui::{Details, Human, Render, counted, when};

/// Show a collection
#[derive(Args, Debug)]
pub struct GetCollection {
    /// Collection slug
    #[arg(value_name = "SLUG", value_parser = NonEmptyStringValueParser::new())]
    pub collection: String,
}

impl Command for GetCollection {
    const NAME: &'static str = "get";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = "The collection, as the Tracel Console describes it.";
    type Scope = Project;
    type Output = ModelCollectionResponse;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        read_collection(&project.connect(context)?, &self.collection)
    }
}

/// Read collection `slug`, which the Tracel Console may not have.
pub fn read_collection(
    console: &ProjectConsole,
    slug: &str,
) -> anyhow::Result<ModelCollectionResponse> {
    console.find(collection(slug), |client, project| {
        client.get_model_collection(&project.namespace, &project.name, slug)
    })
}

impl Render for ModelCollectionResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Details::new()
            .field("Name", &self.name)
            .optional("Description", self.description.as_ref())
            .field("Created at", when(&self.created_at))
            .field("Created by", &self.created_by.username)
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(format!(
            "Collection '{}' holds {}.",
            self.slug,
            counted(self.model_count, ["model", "models"])
        ))
    }
}
