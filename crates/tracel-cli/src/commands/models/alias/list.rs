use std::io;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use tracel_client::console::model::response::ModelAliasListResponse;

use crate::command::{Command, Effect, Project};
use crate::commands::models::resource::model;
use crate::context::CliContext;
use crate::ui::{Human, Render, Table, list_summary};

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
    type Scope = Project;
    type Output = ModelAliasListResponse;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<ModelAliasListResponse> {
        let console = project.connect(context)?;
        console.find(model(&self.model), |client, project| {
            client.list_model_aliases(&project.namespace, &project.name, &self.model)
        })
    }
}

impl Render for ModelAliasListResponse {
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
        Some(list_summary(
            self.items.len(),
            self.total as u64,
            ["alias", "aliases"],
            "No aliases yet.",
        ))
    }
}
