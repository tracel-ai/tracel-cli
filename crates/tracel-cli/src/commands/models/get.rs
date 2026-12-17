use std::io;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use tracel_client::console::model::response::ModelResponse;

use super::resource::model;
use super::wording::alias_summary;
use crate::command::{Command, Effect, Project};
use crate::console::ProjectConsole;
use crate::context::CliContext;
use crate::ui::{Details, Human, Render, when};

/// Show a model
#[derive(Args, Debug)]
pub struct GetModel {
    /// Model name
    #[arg(value_name = "MODEL", value_parser = NonEmptyStringValueParser::new())]
    pub model: String,
}

impl Command for GetModel {
    const NAME: &'static str = "get";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = "The model, as the Tracel Console describes it.";
    type Scope = Project;
    type Output = ModelResponse;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<ModelResponse> {
        let console = project.connect(context)?;
        read_model(&console, &self.model)
    }
}

/// Read model `model_name`, which the Tracel Console may not have.
pub fn read_model(console: &ProjectConsole, model_name: &str) -> anyhow::Result<ModelResponse> {
    console.find(model(model_name), |client, project| {
        client.get_model(&project.namespace, &project.name, model_name)
    })
}

impl Render for ModelResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        let details = Details::new();
        let details = if self.display_name == self.name {
            details
        } else {
            details.field("Display name", &self.display_name)
        };
        let details = match &self.collection {
            Some(collection) => details.field(
                "Collection",
                format!("{} ({})", collection.name, collection.slug),
            ),
            None => details,
        };
        details
            .optional("Description", self.description.as_ref())
            .field("Versions", self.version_count)
            .field("Aliases", alias_summary(&self.aliases))
            .field("Created at", when(&self.created_at))
            .field("Created by", &self.created_by.username)
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(match self.latest_version {
            Some(version) => format!("Model '{}' is at v{version}.", self.name),
            None => format!("Model '{}' has no versions yet.", self.name),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::models::sample;
    use crate::test_support::plain;

    #[test]
    fn given_a_model_in_a_collection_when_showing_it_then_the_collection_is_named_with_its_slug() {
        let text = plain(&sample::model("weights", Some("qwen3.8-27b")));

        let line = text
            .lines()
            .find(|line| line.contains("Collection"))
            .unwrap();
        assert!(line.contains("Qwen3.8 27B"), "{text}");
        assert!(line.contains("qwen3.8-27b"), "{text}");
    }

    #[test]
    fn given_a_model_in_no_collection_when_showing_it_then_there_is_no_collection_line() {
        let text = plain(&sample::model("weights", None));

        assert!(!text.contains("Collection"), "{text}");
    }
}
