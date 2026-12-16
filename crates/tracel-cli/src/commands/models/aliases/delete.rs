use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;

use crate::command::{Command, Effect, Project};
use crate::commands::models::resource::model_alias;
use crate::context::CliContext;
use crate::ui::{FlowResult, Layout};

/// Delete an alias
#[derive(Args, Debug)]
pub struct DeleteModelAlias {
    /// Model name
    #[arg(value_name = "MODEL", value_parser = NonEmptyStringValueParser::new())]
    pub model: String,
    /// Alias name
    #[arg(value_parser = NonEmptyStringValueParser::new())]
    pub alias: String,
}

#[derive(Serialize)]
pub struct AliasDeleted {
    pub model: String,
    pub alias: String,
    pub deleted: bool,
}

impl Command for DeleteModelAlias {
    const NAME: &'static str = "delete";
    const EFFECT: Effect = Effect::Write;
    type Scope = Project;
    type Output = FlowResult<AliasDeleted>;

    fn layout(&self) -> Layout {
        Layout::flow(format!(
            "Delete alias '{}' of model '{}'",
            self.alias, self.model
        ))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let console = project.connect(context)?;
        console.find(model_alias(&self.model, &self.alias), |client, project| {
            client.remove_model_alias(&project.namespace, &project.name, &self.model, &self.alias)
        })?;
        let summary = format!("Deleted alias '{}' of '{}'.", self.alias, self.model);
        Ok(FlowResult::new(
            AliasDeleted {
                model: self.model,
                alias: self.alias,
                deleted: true,
            },
            summary,
        ))
    }
}
