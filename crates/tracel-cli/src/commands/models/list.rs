use std::io;

use clap::Args;
use tracel_client::console::model::response::{ModelListResponse, ModelResponse};

use super::wording::alias_summary;
use crate::command::{Command, Effect, Project};
use crate::context::CliContext;
use crate::ui::{Human, Render, Table, list_summary, when};

/// List the project's models
#[derive(Args, Debug)]
pub struct ListModels;

impl Command for ListModels {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = ModelListResponse;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<ModelListResponse> {
        let console = project.connect(context)?;
        console.ask(|client, project| client.list_models(&project.namespace, &project.name))
    }
}

impl Render for ModelListResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["NAME", "VERSIONS", "LATEST", "ALIASES", "CREATED AT"])
            .shrink("ALIASES")
            .rows(self.items.iter().map(|model| {
                [
                    model.name.clone(),
                    model.version_count.to_string(),
                    latest_version(model),
                    alias_summary(&model.aliases),
                    when(&model.created_at),
                ]
            }))
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(list_summary(
            self.items.len(),
            self.total as u64,
            ["model", "models"],
            "No models in this project yet.",
        ))
    }
}

fn latest_version(model: &ModelResponse) -> String {
    model
        .latest_version
        .map(|version| format!("v{version}"))
        .unwrap_or_default()
}
