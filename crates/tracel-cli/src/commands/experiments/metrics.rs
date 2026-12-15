use std::io::{self, Write};

use clap::Args;
use tracel_client::console::experiment::request::{MetricAggregatedQuery, MetricSummaryQuery};
use tracel_client::console::experiment::response::{
    MetricMetadataResponse, MetricResponse, MetricSummaryResponse,
};

use super::resource::experiment;
use crate::command::{Command, Effect, Project};
use crate::console::ProjectConsole;
use crate::context::CliContext;
use crate::ui::{Human, Outcome, Render, Table, counted, number};

/// List metrics, or show one metric's series
#[derive(Args, Debug)]
pub struct ShowExperimentMetrics {
    /// Experiment number
    #[arg(value_parser = clap::value_parser!(i32).range(1..))]
    pub num: i32,
    /// Show this metric's series
    #[arg(long, value_name = "NAME")]
    pub metric: Option<String>,
    /// Show the metric's summary instead of its series
    #[arg(long, requires = "metric")]
    pub summary: bool,
    /// Show at most this many points
    #[arg(long, value_name = "N", default_value_t = 100, value_parser = clap::value_parser!(i64).range(1..))]
    pub max_points: i64,
    /// Downsample the series by this factor
    #[arg(long, value_name = "N", default_value_t = 1, value_parser = clap::value_parser!(i64).range(1..))]
    pub downsampling: i64,
}

impl Command for ShowExperimentMetrics {
    const NAME: &'static str = "metrics";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = Outcome;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Outcome> {
        let console = project.connect(context)?;
        match (self.metric.as_deref(), self.summary) {
            (None, _) => Ok(self.names(&console)?.into()),
            (Some(metric), true) => Ok(self.summarize(&console, metric)?.into()),
            (Some(metric), false) => Ok(self.series(&console, metric)?.into()),
        }
    }
}

impl ShowExperimentMetrics {
    /// The metrics it recorded, and their groups.
    fn names(&self, console: &ProjectConsole<'_>) -> anyhow::Result<MetricMetadataResponse> {
        console.find(experiment(self.num), |client, project| {
            client.get_metric_metadata(&project.namespace, &project.name, self.num)
        })
    }

    /// The best value of `metric` in each group.
    fn summarize(
        &self,
        console: &ProjectConsole<'_>,
        metric: &str,
    ) -> anyhow::Result<Option<MetricSummaryResponse>> {
        let query = MetricSummaryQuery {
            metric: metric.to_string(),
        };
        console.find(experiment(self.num), |client, project| {
            client.get_metric_summary(&project.namespace, &project.name, self.num, query)
        })
    }

    /// The points of `metric`, in each group.
    fn series(
        &self,
        console: &ProjectConsole<'_>,
        metric: &str,
    ) -> anyhow::Result<Option<MetricResponse>> {
        let query = MetricAggregatedQuery {
            metric: metric.to_string(),
            max_points: self.max_points,
            downsampling_factor: self.downsampling,
        };
        console.find(experiment(self.num), |client, project| {
            client.get_metrics(&project.namespace, &project.name, self.num, query)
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

impl Render for Option<MetricResponse> {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        let Some(metrics) = self else {
            let none = out.dim("No metric series available.");
            return writeln!(out, "{none}");
        };
        Table::new(["GROUP", "EPOCH", "ITERATION", "VALUE", "LOW", "HIGH"])
            .empty("No points in this series.")
            .rows(metrics.groups.iter().flat_map(|group| {
                group.entries.iter().map(|entry| {
                    [
                        group.name.clone(),
                        entry.epoch.to_string(),
                        entry.iteration.to_string(),
                        number(entry.value),
                        number(entry.low),
                        number(entry.high),
                    ]
                })
            }))
            .write(out)
    }
}

impl Render for Option<MetricSummaryResponse> {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        let Some(summary) = self else {
            let none = out.dim("No metric summary available.");
            return writeln!(out, "{none}");
        };
        Table::new(["GROUP", "OPTIMAL VALUE", "EPOCH"])
            .empty("No metric groups.")
            .rows(summary.groups.iter().map(|group| {
                [
                    group.group.clone(),
                    number(group.optimal_value),
                    group.epoch.to_string(),
                ]
            }))
            .write(out)
    }
}
