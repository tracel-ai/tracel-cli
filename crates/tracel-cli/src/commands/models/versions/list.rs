use std::io;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use tracel_client::console::model::request::ModelVersionListState;
use tracel_client::console::model::response::ModelVersionListResponse;

use crate::command::{Command, Effect, Project};
use crate::commands::models::resource::model;
use crate::commands::models::wording::{source_name, state_name};
use crate::context::CliContext;
use crate::ui::{Human, Render, Table, list_summary, size, when};

/// List a model's versions
#[derive(Args, Debug)]
pub struct ListModelVersions {
    /// Model name
    #[arg(value_name = "MODEL", value_parser = NonEmptyStringValueParser::new())]
    pub model: String,
    /// Include pending, failed and deleted versions
    #[arg(long)]
    pub all: bool,
}

impl Command for ListModelVersions {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = ModelVersionListResponse;

    fn run(
        self,
        project: Project,
        context: &CliContext,
    ) -> anyhow::Result<ModelVersionListResponse> {
        let console = project.connect(context)?;
        console.find(model(&self.model), |client, project| {
            let (namespace, name) = (&project.namespace, &project.name);
            if self.all {
                client.list_model_versions_in_state(
                    namespace,
                    name,
                    &self.model,
                    ModelVersionListState::All,
                )
            } else {
                client.list_model_versions(namespace, name, &self.model)
            }
        })
    }
}

impl Render for ModelVersionListResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new([
            "VERSION",
            "STATE",
            "SOURCE",
            "SIZE",
            "ALIASES",
            "CREATED AT",
        ])
        .shrink("ALIASES")
        .rows(self.items.iter().map(|version| {
            let source = match &version.experiment {
                Some(experiment) => format!(
                    "{} (experiment {})",
                    source_name(version.source_kind),
                    experiment.experiment_num
                ),
                None => source_name(version.source_kind).into(),
            };
            [
                format!("v{}", version.version),
                state_name(version.state).into(),
                source,
                size(version.size),
                version.aliases.join(", "),
                when(&version.created_at),
            ]
        }))
        .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(list_summary(
            self.items.len(),
            self.total as u64,
            ["version", "versions"],
            "No versions yet.",
        ))
    }
}
