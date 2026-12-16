use std::io;

use clap::Args;
use tracel_client::console::artifact::response::ArtifactResponse;

use super::manifest;
use crate::command::{Command, Effect, Project};
use crate::commands::experiments::experiment;
use crate::context::CliContext;
use crate::ui::{Human, Listed, Paging, Render, Table, when};

/// List an experiment's artifacts
#[derive(Args, Debug)]
pub struct ListArtifacts {
    /// Experiment number
    #[arg(value_parser = clap::value_parser!(i32).range(1..))]
    pub experiment: i32,
    /// Show only artifacts whose name contains this text
    #[arg(long, value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub name: Option<String>,
    #[command(flatten)]
    pub paging: Paging,
}

impl Command for ListArtifacts {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = Listed<ArtifactResponse>;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let console = project.connect(context)?;
        let listed = console.find(experiment(self.experiment), |client, project| {
            let (namespace, name) = (&project.namespace, &project.name);
            match &self.name {
                Some(filter) => {
                    client.list_artifacts_by_name(namespace, name, self.experiment, filter)
                }
                None => client.list_artifacts(namespace, name, self.experiment),
            }
        })?;
        Ok(self.paging.cut(listed.items))
    }
}

impl Render for Listed<ArtifactResponse> {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["NAME", "KIND", "FILES", "CREATED AT"])
            .rows(self.items.iter().map(|artifact| {
                [
                    artifact.name.clone(),
                    artifact.kind.clone(),
                    manifest::files(&artifact.manifest)
                        .map(|files| files.len().to_string())
                        .unwrap_or_default(),
                    when(&artifact.created_at),
                ]
            }))
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(self.tally(
            ["artifact", "artifacts"],
            "No artifacts in this experiment.",
        ))
    }
}
