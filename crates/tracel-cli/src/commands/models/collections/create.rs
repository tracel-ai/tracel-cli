use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use tracel_client::console::model_collection::request::CreateModelCollectionRequest;
use tracel_client::console::model_collection::response::ModelCollectionResponse;

use super::naming::explain_refusal;
use crate::command::{Command, Effect, Project};
use crate::context::CliContext;
use crate::ui::{FlowResult, Layout};

/// Create a collection
#[derive(Args, Debug)]
pub struct CreateCollection {
    /// Collection name, from which the Tracel Console derives its slug
    #[arg(value_name = "NAME", value_parser = NonEmptyStringValueParser::new())]
    pub name: String,
    /// Describe the collection
    #[arg(long, value_name = "TEXT")]
    pub description: Option<String>,
}

impl Command for CreateCollection {
    const NAME: &'static str = "create";
    const EFFECT: Effect = Effect::Write;
    const RETURNS: &'static str = "The collection, as the Tracel Console describes it.";
    type Scope = Project;
    type Output = FlowResult<ModelCollectionResponse>;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Create collection '{}'", self.name))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let console = project.connect(context)?;
        let name = self.name;
        let created = console
            .ask(|client, project| {
                client.create_model_collection(
                    &project.namespace,
                    &project.name,
                    CreateModelCollectionRequest {
                        name: name.clone(),
                        description: self.description,
                    },
                )
            })
            .map_err(|error| explain_refusal(error, console.project(), &name, context))?;
        let summary = format!(
            "Created collection '{}' with slug '{}'.",
            created.name, created.slug
        );
        Ok(FlowResult::new(created, summary))
    }
}
