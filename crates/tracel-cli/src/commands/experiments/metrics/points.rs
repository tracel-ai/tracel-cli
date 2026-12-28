use std::io::{self, Write};

use chrono::DateTime;
use clap::Args;
use tracel_client::console::experiment::request::MetricPointsQuery;
use tracel_client::console::experiment::response::{MetricPointsResponse, SeriesPointsResponse};

use super::series::{Steps, series_title};
use crate::command::{Command, Effect, Project};
use crate::commands::experiments::experiment;
use crate::context::CliContext;
use crate::ui::{Human, Render, Table, counted, log_time, number};

/// Show the points of a metric as they were logged
///
/// It reads the first `--limit` points of every series of the metric, over the whole run or from
/// `--from` to `--to`, both included. `has_more` says that a series has more points in those
/// steps after the ones shown, which `--from` set to the step after its last one reads.
/// `time_ms` is when a point was logged, and is null when no time was recorded.
/// `experiments metrics get` sums up a whole run instead.
///
/// `series` is empty when the experiment has no such metric, and a series whose value was logged
/// without a step has no points.
#[derive(Args, Debug)]
pub struct ShowExperimentMetricPoints {
    /// Experiment number
    #[arg(value_parser = clap::value_parser!(i32).range(1..))]
    pub num: i32,
    /// Metric name
    #[arg(value_name = "NAME", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub metric: String,
    #[command(flatten)]
    pub steps: Steps,
    /// Show at most this many points of each series, up to 10000
    #[arg(long, value_name = "N", default_value_t = 100, value_parser = clap::value_parser!(u32).range(1..=10000))]
    pub limit: u32,
}

impl Command for ShowExperimentMetricPoints {
    const NAME: &'static str = "points";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = MetricPointsResponse;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let console = project.connect(context)?;
        let query = MetricPointsQuery {
            metric: self.metric,
            from: self.steps.from,
            to: self.steps.to,
            limit: Some(self.limit),
        };
        console.find(experiment(self.num), |client, project| {
            client.get_metric_points(&project.namespace, &project.name, self.num, query)
        })
    }
}

impl Render for MetricPointsResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        for (position, series) in self.series.iter().enumerate() {
            if position > 0 {
                writeln!(out)?;
            }
            write_series(series, out)?;
        }
        Ok(())
    }

    fn summary(&self) -> Option<String> {
        let Some(first) = self.series.first() else {
            return Some("The experiment has no such metric.".to_string());
        };
        let shown = self.series.iter().map(|series| series.points.len() as u64);
        let found = format!(
            "{} of {} in {}",
            counted(shown.sum(), ["point", "points"]),
            first.key.name,
            counted(self.series.len() as u64, ["series", "series"])
        );
        Some(match self.series.iter().any(|series| series.has_more) {
            true => format!("The first {found}: more follow."),
            false => format!("{found}."),
        })
    }
}

fn write_series(series: &SeriesPointsResponse, out: &mut Human<'_>) -> io::Result<()> {
    out.heading(series_title(&series.key))?;
    Table::new(["STEP", "TIME", "VALUE"])
        .empty("No points.")
        .rows(series.points.iter().map(|point| {
            [
                point.step.to_string(),
                time_text(point.time_ms),
                number(point.value),
            ]
        }))
        .write(out)?;
    match more_after(series) {
        Some(note) => writeln!(out, "{}", out.dim(note)),
        None => Ok(()),
    }
}

/// That `series` has points after the last one shown, when it does.
fn more_after(series: &SeriesPointsResponse) -> Option<String> {
    let last = series.points.last()?;
    series
        .has_more
        .then(|| format!("More points follow step {}.", last.step))
}

/// When a point was logged, in the local zone to the second, or nothing without a time.
fn time_text(time_ms: Option<i64>) -> String {
    time_ms
        .and_then(DateTime::from_timestamp_millis)
        .map(|time| log_time(&time.to_rfc3339()))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::experiment::response::MetricPointResponse;

    use super::*;
    use crate::commands::experiments::metrics::sample::key;

    fn series(steps: &[u64], has_more: bool) -> SeriesPointsResponse {
        SeriesPointsResponse {
            key: key("loss", &[], None),
            points: steps
                .iter()
                .map(|&step| MetricPointResponse {
                    step,
                    time_ms: None,
                    value: 0.5,
                })
                .collect(),
            has_more,
        }
    }

    #[rstest]
    #[case::more(series(&[0, 4], true), Some("More points follow step 4."))]
    #[case::all_shown(series(&[0, 4], false), None)]
    fn given_a_series_when_writing_it_then_it_says_the_step_after_which_points_were_left_out(
        #[case] series: SeriesPointsResponse,
        #[case] expected: Option<&str>,
    ) {
        let note = more_after(&series);

        assert_eq!(note.as_deref(), expected);
    }

    #[rstest]
    #[case::more(true, "The first 2 points of loss in 1 series: more follow.")]
    #[case::all_shown(false, "2 points of loss in 1 series.")]
    fn given_points_when_summing_them_up_then_it_says_whether_more_follow(
        #[case] has_more: bool,
        #[case] expected: &str,
    ) {
        let points = MetricPointsResponse {
            series: vec![series(&[0, 1], has_more)],
        };

        let summary = points.summary();

        assert_eq!(summary.as_deref(), Some(expected));
    }
}
