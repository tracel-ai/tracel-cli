use std::io;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use tracel_client::console::model::response::ModelVersionResponse;

use crate::command::{Command, Effect, Project};
use crate::commands::models::resource::version_or_alias;
use crate::commands::models::wording::{source_name, state_name};
use crate::context::CliContext;
use crate::ui::{Details, Human, Render, Table, short_digest, size, when};

/// Show a version of a model, with its files and metadata
#[derive(Args, Debug)]
pub struct GetModelVersion {
    /// Model name
    #[arg(value_name = "MODEL", value_parser = NonEmptyStringValueParser::new())]
    pub model: String,
    /// The version: latest, 7, v7 or an alias
    #[arg(value_name = "REF", value_parser = NonEmptyStringValueParser::new())]
    pub reference: String,
}

impl Command for GetModelVersion {
    const NAME: &'static str = "get";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = "The version, as the Tracel Console describes it.";
    type Scope = Project;
    type Output = ModelVersionResponse;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<ModelVersionResponse> {
        let console = project.connect(context)?;
        console.find(
            version_or_alias(&self.model, &self.reference),
            |client, project| {
                client.resolve_model_version_ref(
                    &project.namespace,
                    &project.name,
                    &self.model,
                    &self.reference,
                )
            },
        )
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
