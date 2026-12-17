use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use tracel_client::console::model::request::SetModelAliasRequest;
use tracel_client::console::model::response::ModelAliasResponse;

use crate::command::{Command, Effect, Project};
use crate::commands::models::resource::model_version;
use crate::context::CliContext;
use crate::ui::{FlowResult, Layout};

/// Point an alias at a ready version
#[derive(Args, Debug)]
pub struct SetModelAlias {
    /// Model name
    #[arg(value_name = "MODEL", value_parser = NonEmptyStringValueParser::new())]
    pub model: String,
    /// Alias name
    #[arg(value_parser = NonEmptyStringValueParser::new())]
    pub alias: String,
    /// Version number
    #[arg(value_parser = clap::value_parser!(u32).range(1..))]
    pub version: u32,
    /// Move it only if it points at this version now
    #[arg(long, value_name = "VERSION", value_parser = clap::value_parser!(u32).range(1..))]
    pub expect: Option<u32>,
}

impl Command for SetModelAlias {
    const NAME: &'static str = "set";
    const EFFECT: Effect = Effect::Write;
    const RETURNS: &'static str = "The alias, as the Tracel Console describes it.";
    type Scope = Project;
    type Output = FlowResult<ModelAliasResponse>;

    fn layout(&self) -> Layout {
        Layout::flow(format!(
            "Point alias '{}' of model '{}' at v{}",
            self.alias, self.model, self.version
        ))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let console = project.connect(context)?;
        let alias = console.find(
            model_version(&self.model, self.version),
            |client, project| {
                client.set_model_alias(
                    &project.namespace,
                    &project.name,
                    &self.model,
                    &self.alias,
                    SetModelAliasRequest {
                        version: self.version,
                        expected_current_version: self.expect,
                    },
                )
            },
        )?;
        let summary = format!(
            "Alias '{}' of '{}' points to v{}.",
            alias.alias, self.model, alias.version
        );
        Ok(FlowResult::new(alias, summary))
    }
}
