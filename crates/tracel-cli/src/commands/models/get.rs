use std::io;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use tracel_client::console::model::response::{ModelResponse, ModelVersionResponse};

use super::resource::{model, version_or_alias};
use super::wording::{alias_summary, source_name, state_name};
use crate::command::{Command, Effect, Project};
use crate::console::ProjectConsole;
use crate::context::CliContext;
use crate::ui::{Details, Human, Outcome, Render, Table, short_digest, size, when};

/// Show a model, or one of its versions
#[derive(Args, Debug)]
pub struct GetModel {
    /// Model name
    #[arg(value_name = "MODEL", value_parser = NonEmptyStringValueParser::new())]
    pub model: String,
    /// Show this version: latest, 7, v7 or an alias
    #[arg(long, value_name = "REF", value_parser = NonEmptyStringValueParser::new())]
    pub version: Option<String>,
}

impl Command for GetModel {
    const NAME: &'static str = "get";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    /// A model, or a version of it when `--version` says which.
    type Output = Outcome;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Outcome> {
        let console = project.connect(context)?;
        match &self.version {
            Some(reference) => get_version(&console, &self.model, reference),
            None => get_model(&console, &self.model),
        }
    }
}

fn get_version(
    console: &ProjectConsole,
    model_name: &str,
    reference: &str,
) -> anyhow::Result<Outcome> {
    let version = console.find(
        version_or_alias(model_name, reference),
        |client, project| {
            client.resolve_model_version_ref(
                &project.namespace,
                &project.name,
                model_name,
                reference,
            )
        },
    )?;
    Ok(version.into())
}

fn get_model(console: &ProjectConsole, model_name: &str) -> anyhow::Result<Outcome> {
    read_model(console, model_name).map(Outcome::from)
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

impl Render for ModelVersionResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        let details = Details::new()
            .field("Source", source_name(self.source_kind))
            .optional(
                "Experiment",
                self.experiment
                    .as_ref()
                    .map(|experiment| experiment.experiment_num),
            )
            .field("Size", size(self.size))
            .field("Digest", short_digest(&self.digest))
            .field("Aliases", self.aliases.join(", "))
            .field("Created at", when(&self.created_at))
            .field("Created by", &self.created_by.username);
        match &self.failure_reason {
            Some(reason) => details.field("Failure reason", reason),
            None => details,
        }
        .write(out)?;
        out.heading("Files")?;
        Table::new(["PATH", "SIZE", "CHECKSUM"])
            .empty("No files.")
            .rows(self.manifest.files.iter().map(|file| {
                [
                    file.rel_path.clone(),
                    size(file.size_bytes),
                    short_digest(&file.checksum).to_string(),
                ]
            }))
            .write(out)?;
        Details::new()
            .section("Metadata", &self.metadata)
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(format!(
            "Version v{} is {}.",
            self.version,
            state_name(self.state)
        ))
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
