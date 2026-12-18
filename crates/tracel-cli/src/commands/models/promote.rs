use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde_json::Value;
use tracel_client::console::model::request::{PromoteModelVersionRequest, SetModelAliasRequest};
use tracel_client::console::model::response::ModelVersionResponse;

use super::collections::CollectionFiler;
use super::metadata::parse_metadata;
use super::model_creator::ModelCreator;
use super::resource::model;
use crate::command::{Command, Effect, Project};
use crate::commands::experiments::find_artifact;
use crate::console::ProjectConsole;
use crate::context::CliContext;
use crate::ui::{FlowResult, Layout};

/// Make an experiment artifact a new model version
///
/// The artifact is found as `experiments artifacts pull` finds it, and `--create` and
/// `--collection` work as they do for `models push`. With `--alias`, the alias is pointed at
/// the new version once it exists, and the version shown has it.
#[derive(Args, Debug)]
pub struct PromoteModel {
    /// Model name
    #[arg(value_name = "MODEL", value_parser = NonEmptyStringValueParser::new())]
    pub model: String,
    /// Promote from this experiment number
    #[arg(long, value_name = "NUM", value_parser = clap::value_parser!(i32).range(1..))]
    pub experiment: i32,
    /// Promote this artifact, by name or id
    #[arg(long, value_name = "NAME|ID", value_parser = NonEmptyStringValueParser::new())]
    pub artifact: String,
    /// Point this alias at the new version
    #[arg(long, value_parser = NonEmptyStringValueParser::new())]
    pub alias: Option<String>,
    /// Attach this JSON object to the new version
    #[arg(long, value_name = "JSON", value_parser = parse_metadata)]
    pub metadata: Option<Value>,
    #[command(flatten)]
    pub creator: ModelCreator,
    #[command(flatten)]
    pub filer: CollectionFiler,
}

impl Command for PromoteModel {
    const NAME: &'static str = "promote";
    const EFFECT: Effect = Effect::Write;
    const RETURNS: &'static str = "The new version, as the Tracel Console describes it.";
    type Scope = Project;
    type Output = FlowResult<ModelVersionResponse>;

    fn layout(&self) -> Layout {
        Layout::flow(format!(
            "Promote artifact '{}' of experiment {} to model '{}'",
            self.artifact, self.experiment, self.model
        ))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let console = project.connect(context)?;
        self.filer.check(&console)?;
        let artifact = find_artifact(&console, context, self.experiment, &self.artifact)?;
        self.creator.ensure_model(&console, &self.model, context)?;
        self.filer.file(&console, &self.model, context)?;
        let promoted = console.find(model(&self.model), |client, project| {
            client.promote_model_version(
                &project.namespace,
                &project.name,
                &self.model,
                PromoteModelVersionRequest {
                    experiment_num: self.experiment,
                    experiment_file_id: artifact.id.clone(),
                    metadata: self.metadata,
                },
            )
        })?;
        let version = match &self.alias {
            Some(alias) => point_alias(&console, &self.model, alias, promoted.version)?,
            None => promoted,
        };
        let summary = format!(
            "Promoted artifact '{}' to '{}' v{}.",
            artifact.name, self.model, version.version
        );
        Ok(FlowResult::new(version, summary))
    }
}

/// Point `alias` of model `model_name` at `version`, and read the version again to show it
/// with the alias.
fn point_alias(
    console: &ProjectConsole,
    model_name: &str,
    alias: &str,
    version: u32,
) -> anyhow::Result<ModelVersionResponse> {
    console.find(model(model_name), |client, project| {
        client.set_model_alias(
            &project.namespace,
            &project.name,
            model_name,
            alias,
            SetModelAliasRequest {
                version,
                expected_current_version: None,
            },
        )
    })?;
    console.find(model(model_name), |client, project| {
        client.get_model_version(&project.namespace, &project.name, model_name, version)
    })
}
