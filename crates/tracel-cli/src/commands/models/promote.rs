use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde_json::Value;
use tracel_client::console::model::request::{PromoteModelVersionRequest, SetModelAliasRequest};
use tracel_client::console::model::response::ModelVersionResponse;

use super::auto_create::AutoCreate;
use super::metadata::parse_metadata;
use super::resource::{experiment, model};
use crate::command::{Command, Effect, Project};
use crate::console::ProjectConsole;
use crate::context::CliContext;
use crate::helpers::select_artifact;
use crate::ui::{Declined, FlowResult, Layout};

/// Make an experiment artifact a new model version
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
    pub auto_create: AutoCreate,
}

impl Command for PromoteModel {
    const NAME: &'static str = "promote";
    const EFFECT: Effect = Effect::Write;
    type Scope = Project;
    type Output = FlowResult<ModelVersionResponse>;

    fn layout(&self) -> Layout {
        Layout::flow(format!(
            "Promote artifact '{}' of experiment {} to model '{}'",
            self.artifact, self.experiment, self.model
        ))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        self.auto_create.validate()?;
        let console = project.connect(context)?;
        let artifacts = console.find(experiment(self.experiment), |client, project| {
            client.list_artifacts(&project.namespace, &project.name, self.experiment)
        })?;
        let index = select_artifact(
            artifacts
                .items
                .iter()
                .map(|artifact| (artifact.id.as_str(), artifact.name.as_str())),
            &self.artifact,
            self.experiment,
        )?;
        let artifact = &artifacts.items[index];
        if !self
            .auto_create
            .ensure_model(&console, &self.model, context)?
        {
            return Err(Declined::new("Nothing was promoted.").into());
        }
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
