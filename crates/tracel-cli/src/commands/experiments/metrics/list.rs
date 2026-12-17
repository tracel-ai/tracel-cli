use std::io::{self, Write};

use clap::Args;
use tracel_client::console::experiment::response::MetricMetadataResponse;

use crate::command::{Command, Effect, Project};
use crate::commands::experiments::experiment;
use crate::context::CliContext;
use crate::ui::{Human, Render, Table, counted};

/// List the metrics an experiment recorded, and their groups
#[derive(Args, Debug)]
pub struct ListExperimentMetrics {
    /// Experiment number
    #[arg(value_parser = clap::value_parser!(i32).range(1..))]
    pub num: i32,
}

impl Command for ListExperimentMetrics {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = "The experiment's `metric_types` and `groups`.";
    type Scope = Project;
    type Output = MetricMetadataResponse;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let console = project.connect(context)?;
        console.find(experiment(self.num), |client, project| {
            client.get_metric_metadata(&project.namespace, &project.name, self.num)
        })
    }
}

impl Render for MetricMetadataResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["METRIC"])
            .empty("No metrics recorded.")
            .rows(self.metric_types.iter().map(|name| [name.clone()]))
            .write(out)?;
        writeln!(out)?;
        Table::new(["GROUP"])
            .empty("No metric groups.")
            .rows(self.groups.iter().map(|name| [name.clone()]))
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(format!(
            "{} in {}.",
            counted(self.metric_types.len() as u64, ["metric", "metrics"]),
            counted(self.groups.len() as u64, ["group", "groups"])
        ))
    }
}
