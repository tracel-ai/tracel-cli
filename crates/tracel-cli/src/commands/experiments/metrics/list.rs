use std::io::{self, Write};

use clap::Args;
use serde::Serialize;
use tracel_client::MetricGoal;
use tracel_client::console::experiment::response::{
    MetricOverviewResponse, SeriesOverviewResponse,
};

use super::series::{by_labels, definition_of, goal_text, metric_overview, name_on_activity};
use crate::command::{Command, Effect, Project};
use crate::context::CliContext;
use crate::ui::{Human, Listed, Render, Table, number};

/// What the table says in the goal column of an axis.
const AXIS: &str = "axis";

/// List an experiment's metric series
///
/// A series is one metric with one set of labels, and one activity when it was logged on one.
/// Its `value` is the one logged without a step, or else its last one. `best` is its lowest or
/// highest finite value and the step it was logged at, when the metric has a goal, and is null
/// otherwise. `statistics` sums up its points, and is null when it has none, its value having
/// been logged without a step. A metric that is an axis, such as `epoch`, only serves as an x
/// axis of the others.
#[derive(Args, Debug)]
pub struct ListExperimentMetrics {
    /// Experiment number
    #[arg(value_parser = clap::value_parser!(i32).range(1..))]
    pub num: i32,
}

/// A series of a metric, with what its metric is.
#[derive(Serialize)]
pub struct MetricSeries {
    #[serde(flatten)]
    pub overview: SeriesOverviewResponse,
    pub goal: Option<MetricGoal>,
    pub unit: Option<String>,
    pub description: Option<String>,
    pub axis: bool,
}

impl Command for ListExperimentMetrics {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = Listed<MetricSeries>;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let console = project.connect(context)?;
        Ok(described(metric_overview(&console, self.num)?).into())
    }
}

/// Each series of `overview` with the definition of its metric.
fn described(overview: MetricOverviewResponse) -> Vec<MetricSeries> {
    let MetricOverviewResponse {
        definitions,
        series,
    } = overview;
    series
        .into_iter()
        .map(|overview| {
            let definition = definition_of(&definitions, &overview.key.name);
            MetricSeries {
                goal: definition.and_then(|definition| definition.goal),
                unit: definition.and_then(|definition| definition.unit.clone()),
                description: definition.and_then(|definition| definition.description.clone()),
                axis: definition.is_some_and(|definition| definition.axis),
                overview,
            }
        })
        .collect()
}

impl Render for Listed<MetricSeries> {
    /// Write a table for each set of labels, under it.
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        let rows = self
            .items
            .iter()
            .map(|series| (&series.overview.key.labels, row(series)));
        for (position, (labels, rows)) in by_labels(rows).enumerate() {
            if position > 0 {
                writeln!(out)?;
            }
            if !labels.is_empty() {
                out.heading(labels)?;
            }
            Table::new(["METRIC", "VALUE", "BEST", "BEST STEP", "GOAL"])
                .rows(rows)
                .write(out)?;
        }
        Ok(())
    }

    fn summary(&self) -> Option<String> {
        Some(self.tally(["series", "series"], "No metrics recorded."))
    }
}

fn row(series: &MetricSeries) -> [String; 5] {
    let overview = &series.overview;
    let best = overview.best.as_ref();
    let goal = match (series.axis, series.goal) {
        (true, _) => AXIS,
        (false, goal) => goal.map(goal_text).unwrap_or_default(),
    };
    [
        name_on_activity(&overview.key.name, overview.key.activity),
        overview.value.map(number).unwrap_or_default(),
        best.map(|best| number(best.value)).unwrap_or_default(),
        best.map(|best| best.step.to_string()).unwrap_or_default(),
        goal.to_string(),
    ]
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::experiment::response::{
        MetricDefinitionResponse, ObservationResponse,
    };

    use super::*;
    use crate::commands::experiments::metrics::sample::{axis, definition, key, scalar, series};

    #[test]
    fn given_a_defined_metric_when_describing_its_series_then_each_carries_its_definition() {
        let mut loss = definition("loss", Some(MetricGoal::Minimize));
        loss.unit = Some("nats".into());
        let overview = MetricOverviewResponse {
            definitions: vec![loss],
            series: vec![
                series(key("loss", &[("split", "train")], None), &[(1, 0.5)]),
                series(key("loss", &[("split", "valid")], None), &[(1, 0.6)]),
            ],
        };

        let described = described(overview);

        assert!(described.iter().all(|series| {
            series.goal == Some(MetricGoal::Minimize) && series.unit.as_deref() == Some("nats")
        }));
    }

    #[test]
    fn given_a_metric_without_a_definition_when_describing_it_then_it_has_no_goal_and_is_no_axis() {
        let overview = MetricOverviewResponse {
            definitions: vec![definition("loss", Some(MetricGoal::Minimize))],
            series: vec![series(key("accuracy", &[], None), &[(1, 0.5)])],
        };

        let described = described(overview);

        assert_eq!(described[0].goal, None);
        assert!(!described[0].axis);
    }

    #[rstest]
    #[case::a_goal(definition("loss", Some(MetricGoal::Minimize)), "minimize")]
    #[case::no_goal(definition("loss", None), "")]
    #[case::an_axis(axis("loss"), "axis")]
    fn given_a_series_when_writing_its_row_then_the_goal_column_says_what_its_metric_is(
        #[case] definition: MetricDefinitionResponse,
        #[case] expected: &str,
    ) {
        let overview = MetricOverviewResponse {
            definitions: vec![definition],
            series: vec![series(key("loss", &[], None), &[(1, 0.5)])],
        };

        let row = row(&described(overview)[0]);

        assert_eq!(row[4], expected);
    }

    #[test]
    fn given_a_series_with_a_best_value_when_writing_its_row_then_it_shows_the_value_and_step() {
        let mut logged = series(key("loss", &[], None), &[(3, 0.25), (4, 0.5)]);
        logged.best = Some(ObservationResponse {
            step: 3,
            value: 0.25,
        });
        let overview = MetricOverviewResponse {
            definitions: Vec::new(),
            series: vec![logged],
        };

        let row = row(&described(overview)[0]);

        assert_eq!(row[1..4], ["0.5", "0.25", "3"]);
    }

    #[test]
    fn given_a_value_logged_without_a_step_when_writing_its_row_then_it_has_no_best_value() {
        let overview = MetricOverviewResponse {
            definitions: Vec::new(),
            series: vec![scalar(key("final/score", &[], None), 0.9)],
        };

        let row = row(&described(overview)[0]);

        assert_eq!(row[1..4], ["0.9", "", ""]);
    }

    #[test]
    fn given_a_series_of_an_activity_when_writing_its_row_then_its_metric_names_the_activity() {
        let overview = MetricOverviewResponse {
            definitions: Vec::new(),
            series: vec![series(key("loss", &[], Some(3)), &[(1, 0.5)])],
        };

        let row = row(&described(overview)[0]);

        assert_eq!(row[0], "loss (activity 3)");
    }
}
