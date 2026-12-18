use std::io::{self, Write};

use clap::Args;
use tracel_client::console::experiment::request::{MetricAggregatedQuery, MetricSummaryQuery};
use tracel_client::console::experiment::response::{MetricResponse, MetricSummaryResponse};

use crate::command::{Command, Effect, Project};
use crate::commands::experiments::experiment;
use crate::console::ProjectConsole;
use crate::context::CliContext;
use crate::ui::{Human, Outcome, Render, Table, number};

/// Show a metric's series, or its summary
///
/// With `--summary` it shows the best value of the metric in each group instead of its series.
/// The data is `null` when the experiment has no such series or summary.
#[derive(Args, Debug)]
pub struct GetExperimentMetric {
    /// Experiment number
    #[arg(value_parser = clap::value_parser!(i32).range(1..))]
    pub num: i32,
    /// Metric name
    #[arg(value_name = "NAME", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub metric: String,
    /// Show the metric's summary instead of its series
    #[arg(long)]
    pub summary: bool,
    /// Show at most this many points
    #[arg(long, value_name = "N", default_value_t = 100, value_parser = clap::value_parser!(i64).range(1..))]
    pub max_points: i64,
    /// Downsample the series by this factor
    #[arg(long, value_name = "N", default_value_t = 1, value_parser = clap::value_parser!(i64).range(1..))]
    pub downsampling: i64,
}

impl Command for GetExperimentMetric {
    const NAME: &'static str = "get";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = Outcome;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Outcome> {
        let console = project.connect(context)?;
        if self.summary {
            Ok(self.summarize(&console)?.into())
        } else {
            Ok(self.series(&console)?.into())
        }
    }
}

impl GetExperimentMetric {
    /// The best value of the metric in each group.
    fn summarize(
        &self,
        console: &ProjectConsole<'_>,
    ) -> anyhow::Result<Option<MetricSummaryResponse>> {
        let query = MetricSummaryQuery {
            metric: self.metric.clone(),
        };
        console.find(experiment(self.num), |client, project| {
            client.get_metric_summary(&project.namespace, &project.name, self.num, query)
        })
    }

    /// The points of the metric, in each group.
    fn series(&self, console: &ProjectConsole<'_>) -> anyhow::Result<Option<MetricResponse>> {
        let query = MetricAggregatedQuery {
            metric: self.metric.clone(),
            max_points: self.max_points,
            downsampling_factor: self.downsampling,
        };
        console.find(experiment(self.num), |client, project| {
            client.get_metrics(&project.namespace, &project.name, self.num, query)
        })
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
