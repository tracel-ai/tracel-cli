use std::io::{self, Write};

use clap::Args;
use tracel_client::console::experiment::request::MetricBucketsQuery;
use tracel_client::console::experiment::response::{
    MetricBucketResponse, MetricBucketsResponse, SeriesBucketsResponse,
};

use super::series::{Steps, series_title};
use crate::command::{Command, Effect, Project};
use crate::commands::experiments::experiment;
use crate::context::CliContext;
use crate::ui::{Human, Render, Table, counted, number};

/// Show a metric over its steps
///
/// It sums up every series of the metric in at most `--buckets` buckets, each as wide as the
/// others in steps, over the whole run or from `--from` to `--to`, both included. A bucket has
/// the steps of its first and last points, how many points it holds, and the lowest, average and
/// highest of its finite values, or a null `finite` when it has none. When a bucket holds one
/// point, the three are its value. `experiments metrics points` shows the points as they were
/// logged.
///
/// `series` is empty when the experiment has no such metric, and a series whose value was logged
/// without a step has no buckets.
#[derive(Args, Debug)]
pub struct GetExperimentMetric {
    /// Experiment number
    #[arg(value_parser = clap::value_parser!(i32).range(1..))]
    pub num: i32,
    /// Metric name
    #[arg(value_name = "NAME", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub metric: String,
    #[command(flatten)]
    pub steps: Steps,
    /// Sum up each series in at most this many buckets, up to 2000
    #[arg(long, value_name = "N", default_value_t = 100, value_parser = clap::value_parser!(u32).range(1..=2000))]
    pub buckets: u32,
}

impl Command for GetExperimentMetric {
    const NAME: &'static str = "get";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = MetricBucketsResponse;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let console = project.connect(context)?;
        let query = MetricBucketsQuery {
            metric: self.metric,
            from: self.steps.from,
            to: self.steps.to,
            buckets: Some(self.buckets),
        };
        console.find(experiment(self.num), |client, project| {
            client.get_metric_buckets(&project.namespace, &project.name, self.num, query)
        })
    }
}

impl Render for MetricBucketsResponse {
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
        let buckets = || self.series.iter().flat_map(|series| &series.buckets);
        let points: u64 = buckets().map(|bucket| bucket.points).sum();
        let shown = buckets().count() as u64;
        let found = format!(
            "{} of {} in {}",
            counted(points, ["point", "points"]),
            first.key.name,
            counted(self.series.len() as u64, ["series", "series"])
        );
        Some(match shown < points {
            true => format!(
                "{found}, summed up in {}.",
                counted(shown, ["bucket", "buckets"])
            ),
            false => format!("{found}."),
        })
    }
}

fn write_series(series: &SeriesBucketsResponse, out: &mut Human<'_>) -> io::Result<()> {
    out.heading(series_title(&series.key))?;
    Table::new(["STEP", "POINTS", "LOWEST", "AVERAGE", "HIGHEST"])
        .empty("No points.")
        .rows(series.buckets.iter().map(row))
        .write(out)
}

fn row(bucket: &MetricBucketResponse) -> [String; 5] {
    let [lowest, average, highest] = match &bucket.finite {
        Some(finite) => [finite.lowest, finite.average, finite.highest].map(number),
        None => Default::default(),
    };
    [
        steps_text(bucket.first_step, bucket.last_step),
        points_text(bucket),
        lowest,
        average,
        highest,
    ]
}

/// The steps of a bucket, such as "40-79", or "7" for one step.
fn steps_text(first: u64, last: u64) -> String {
    match first == last {
        true => first.to_string(),
        false => format!("{first}-{last}"),
    }
}

/// How many points a bucket holds, and how many of them aren't finite, such as
/// "40 (2 not finite)".
fn points_text(bucket: &MetricBucketResponse) -> String {
    let finite = bucket.finite.as_ref().map_or(0, |finite| finite.points);
    match bucket.points - finite {
        0 => bucket.points.to_string(),
        not_finite => format!("{} ({not_finite} not finite)", bucket.points),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::experiment::response::FiniteValuesResponse;

    use super::*;
    use crate::commands::experiments::metrics::sample::key;

    fn bucket(first_step: u64, points: u64, finite: u64) -> MetricBucketResponse {
        MetricBucketResponse {
            first_step,
            last_step: first_step + points - 1,
            last_time_ms: None,
            points,
            finite: (finite > 0).then(|| FiniteValuesResponse {
                points: finite,
                lowest: 0.25,
                highest: 0.75,
                average: 0.5,
            }),
        }
    }

    fn curve(buckets: Vec<MetricBucketResponse>) -> MetricBucketsResponse {
        MetricBucketsResponse {
            series: vec![SeriesBucketsResponse {
                key: key("loss", &[], None),
                buckets,
            }],
        }
    }

    #[rstest]
    #[case::one_step(7, 7, "7")]
    #[case::several_steps(40, 79, "40-79")]
    fn given_the_steps_of_a_bucket_when_writing_them_then_one_step_is_written_once(
        #[case] first: u64,
        #[case] last: u64,
        #[case] expected: &str,
    ) {
        let steps = steps_text(first, last);

        assert_eq!(steps, expected);
    }

    #[rstest]
    #[case::all_finite(bucket(0, 40, 40), "40")]
    #[case::some_not_finite(bucket(0, 40, 38), "40 (2 not finite)")]
    #[case::none_finite(bucket(0, 3, 0), "3 (3 not finite)")]
    fn given_a_bucket_when_writing_its_points_then_those_that_are_not_finite_are_counted(
        #[case] bucket: MetricBucketResponse,
        #[case] expected: &str,
    ) {
        let text = points_text(&bucket);

        assert_eq!(text, expected);
    }

    #[test]
    fn given_a_bucket_with_no_finite_value_when_writing_its_row_then_it_shows_no_values() {
        let row = row(&bucket(0, 3, 0));

        assert_eq!(row[2..], ["", "", ""]);
    }

    #[rstest]
    #[case::summed_up(vec![bucket(0, 40, 40), bucket(40, 40, 40)], "80 points of loss in 1 series, summed up in 2 buckets.")]
    #[case::each_point(vec![bucket(0, 1, 1), bucket(1, 1, 1)], "2 points of loss in 1 series.")]
    fn given_a_curve_when_summing_it_up_then_it_says_when_buckets_hold_several_points(
        #[case] buckets: Vec<MetricBucketResponse>,
        #[case] expected: &str,
    ) {
        let summary = curve(buckets).summary();

        assert_eq!(summary.as_deref(), Some(expected));
    }
}
