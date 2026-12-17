use std::io;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use tracel_client::console::model::response::ModelAliasResponse;

use crate::command::{Command, Effect, Project};
use crate::commands::models::resource::model;
use crate::context::CliContext;
use crate::ui::{Human, Listed, Render, Table};

/// List a model's aliases
#[derive(Args, Debug)]
pub struct ListModelAliases {
    /// Model name
    #[arg(value_name = "MODEL", value_parser = NonEmptyStringValueParser::new())]
    pub model: String,
}

impl Command for ListModelAliases {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str =
        "The model's aliases, as the Tracel Console describes them, in `items` with their `total`.";
    type Scope = Project;
    type Output = Listed<ModelAliasResponse>;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let console = project.connect(context)?;
        let listed = console.find(model(&self.model), |client, project| {
            client.list_model_aliases(&project.namespace, &project.name, &self.model)
        })?;
        Ok(listed.items.into())
    }
}

impl Render for Listed<ModelAliasResponse> {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["ALIAS", "VERSION"])
            .rows(
                self.items
                    .iter()
                    .map(|alias| [alias.alias.clone(), format!("v{}", alias.version)]),
            )
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(self.tally(["alias", "aliases"], "No aliases yet."))
    }
}
