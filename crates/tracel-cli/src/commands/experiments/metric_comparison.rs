//! The metric series of two experiments, paired by metric name and labels, and which
//! experiment each pair says is better.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::Serialize;
use tracel_client::console::experiment::response::{
    MetricDefinitionResponse, MetricOverviewResponse, SeriesOverviewResponse,
};
use tracel_client::{MetricGoal, NonFiniteAsText};

use super::metrics::definition_of;

/// One series of a metric in both experiments, with `delta = other - base`.
#[serde_with::serde_as]
#[derive(Debug, PartialEq, Serialize)]
pub struct MetricComparison {
    pub metric: String,
    pub labels: BTreeMap<String, String>,
    /// The goal the two values are judged by, when the experiments declare one and don't
    /// declare opposite ones.
    pub goal: Option<MetricGoal>,
    #[serde_as(as = "Option<NonFiniteAsText>")]
    pub base: Option<f64>,
    #[serde_as(as = "Option<NonFiniteAsText>")]
    pub other: Option<f64>,
    #[serde_as(as = "Option<NonFiniteAsText>")]
    pub delta: Option<f64>,
    pub better: Option<Better>,
    pub base_activity: Option<u64>,
    pub other_activity: Option<u64>,
}

/// Which experiment has the better value of a series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Better {
    Base,
    Other,
    Equal,
}

type Pair<'a> = (
    Option<&'a SeriesOverviewResponse>,
    Option<&'a SeriesOverviewResponse>,
);

/// Pair the series of `base` and `other` by metric name and labels, for the `named` metrics in
/// their order, or else for every metric either has that isn't an axis, sorted by name.
pub fn compare_metrics(
    base: &MetricOverviewResponse,
    other: &MetricOverviewResponse,
    named: &[String],
) -> Vec<MetricComparison> {
    compared_names(base, other, named)
        .into_iter()
        .flat_map(|name| compare_metric(base, other, name))
        .collect()
}

fn compared_names<'a>(
    base: &'a MetricOverviewResponse,
    other: &'a MetricOverviewResponse,
    named: &'a [String],
) -> Vec<&'a str> {
    if !named.is_empty() {
        let mut seen = HashSet::new();
        return named
            .iter()
            .map(String::as_str)
            .filter(|name| seen.insert(*name))
            .collect();
    }
    let is_axis = |name: &str| {
        [base, other].iter().any(|overview| {
            definition_of(&overview.definitions, name).is_some_and(|definition| definition.axis)
        })
    };
    base.series
        .iter()
        .chain(&other.series)
        .map(|series| series.key.name.as_str())
        .filter(|name| !is_axis(name))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn compare_metric(
    base: &MetricOverviewResponse,
    other: &MetricOverviewResponse,
    name: &str,
) -> Vec<MetricComparison> {
    let goal = goal_between(
        goal_of(&base.definitions, name),
        goal_of(&other.definitions, name),
    );
    let label_sets: BTreeSet<&BTreeMap<String, String>> = series_of(base, name)
        .chain(series_of(other, name))
        .map(|series| &series.key.labels)
        .collect();
    label_sets
        .into_iter()
        .flat_map(|labels| {
            let labelled = |overview| {
                series_of(overview, name)
                    .filter(|series| &series.key.labels == labels)
                    .collect()
            };
            pairs(labelled(base), labelled(other))
                .into_iter()
                .map(move |pair| MetricComparison::of(name, labels, goal, pair))
        })
        .collect()
}

fn series_of<'a>(
    overview: &'a MetricOverviewResponse,
    name: &str,
) -> impl Iterator<Item = &'a SeriesOverviewResponse> {
    overview
        .series
        .iter()
        .filter(move |series| series.key.name == name)
}

fn goal_of(definitions: &[MetricDefinitionResponse], name: &str) -> Option<MetricGoal> {
    definition_of(definitions, name).and_then(|definition| definition.goal)
}

/// The goal of a metric the two experiments define: the one either declares, or none when they
/// declare opposite ones.
fn goal_between(base: Option<MetricGoal>, other: Option<MetricGoal>) -> Option<MetricGoal> {
    match (base, other) {
        (Some(base), Some(other)) if base != other => None,
        (base, other) => base.or(other),
    }
}

/// Pair the series of one metric and set of labels. One on each side are a pair whatever their
/// activities. With several, those with no activity are a pair, and each of the others stands
/// alone: activity ids don't match between experiments.
fn pairs<'a>(
    mut base: Vec<&'a SeriesOverviewResponse>,
    mut other: Vec<&'a SeriesOverviewResponse>,
) -> Vec<Pair<'a>> {
    if let ([base], [other]) = (base.as_slice(), other.as_slice()) {
        return vec![(Some(*base), Some(*other))];
    }
    let without_activity = |series: &mut Vec<&'a SeriesOverviewResponse>| {
        let position = series
            .iter()
            .position(|series| series.key.activity.is_none())?;
        Some(series.remove(position))
    };
    let plain = match (without_activity(&mut base), without_activity(&mut other)) {
        (None, None) => None,
        pair => Some(pair),
    };
    plain
        .into_iter()
        .chain(base.into_iter().map(|series| (Some(series), None)))
        .chain(other.into_iter().map(|series| (None, Some(series))))
        .collect()
}

/// The value of a series that is compared: its best by `goal`, or else its value.
fn compared_value(series: &SeriesOverviewResponse, goal: Option<MetricGoal>) -> Option<f64> {
    goal.zip(series.statistics.as_ref())
        .and_then(|(goal, statistics)| match goal {
            MetricGoal::Minimize => statistics.lowest.as_ref(),
            MetricGoal::Maximize => statistics.highest.as_ref(),
        })
        .map(|best| best.value)
        .or(series.value)
}

impl MetricComparison {
    fn of(
        metric: &str,
        labels: &BTreeMap<String, String>,
        goal: Option<MetricGoal>,
        (base, other): Pair<'_>,
    ) -> Self {
        let base_value = base.and_then(|series| compared_value(series, goal));
        let other_value = other.and_then(|series| compared_value(series, goal));
        let finite = base_value
            .zip(other_value)
            .filter(|(base, other)| base.is_finite() && other.is_finite());
        Self {
            metric: metric.to_string(),
            labels: labels.clone(),
            goal,
            base: base_value,
            other: other_value,
            delta: finite.map(|(base, other)| other - base),
            better: goal
                .zip(finite)
                .map(|(goal, (base, other))| Better::by(goal, base, other)),
            base_activity: base.and_then(|series| series.key.activity),
            other_activity: other.and_then(|series| series.key.activity),
        }
    }
}

impl Better {
    /// The word the table shows, the same as in JSON.
    pub fn text(self) -> &'static str {
        match self {
            Self::Base => "base",
            Self::Other => "other",
            Self::Equal => "equal",
        }
    }

    fn by(goal: MetricGoal, base: f64, other: f64) -> Self {
        if base == other {
            return Self::Equal;
        }
        match (goal, other < base) {
            (MetricGoal::Minimize, true) | (MetricGoal::Maximize, false) => Self::Other,
            (MetricGoal::Minimize, false) | (MetricGoal::Maximize, true) => Self::Base,
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::commands::experiments::metrics::{axis, definition, key, labels, scalar, series};

    const MINIMIZE: Option<MetricGoal> = Some(MetricGoal::Minimize);
    const MAXIMIZE: Option<MetricGoal> = Some(MetricGoal::Maximize);

    fn overview(
        definitions: Vec<MetricDefinitionResponse>,
        series: Vec<SeriesOverviewResponse>,
    ) -> MetricOverviewResponse {
        MetricOverviewResponse {
            definitions,
            series,
        }
    }

    /// An experiment whose `loss`, with `goal`, went from 0.4 down to 0.2 and ended at `last`.
    fn loss(goal: Option<MetricGoal>, last: f64) -> MetricOverviewResponse {
        overview(
            vec![definition("loss", goal)],
            vec![series(
                key("loss", &[], None),
                &[(0, 0.4), (1, 0.2), (2, last)],
            )],
        )
    }

    /// An experiment that scored `value` once, without a step.
    fn scored(goal: Option<MetricGoal>, value: f64) -> MetricOverviewResponse {
        overview(
            vec![definition("score", goal)],
            vec![scalar(key("score", &[], None), value)],
        )
    }

    #[rstest]
    #[case::lower_when_minimizing(MINIMIZE, 0.5, 0.25, Better::Other)]
    #[case::higher_when_minimizing(MINIMIZE, 0.25, 0.5, Better::Base)]
    #[case::higher_when_maximizing(MAXIMIZE, 0.25, 0.5, Better::Other)]
    #[case::lower_when_maximizing(MAXIMIZE, 0.5, 0.25, Better::Base)]
    #[case::the_same(MINIMIZE, 0.5, 0.5, Better::Equal)]
    fn given_a_goal_when_comparing_two_values_then_the_delta_is_other_minus_base_and_the_goal_judges(
        #[case] goal: Option<MetricGoal>,
        #[case] base: f64,
        #[case] other: f64,
        #[case] better: Better,
    ) {
        let compared = compare_metrics(&scored(goal, base), &scored(goal, other), &[]);

        assert_eq!(compared[0].delta, Some(other - base));
        assert_eq!(compared[0].better, Some(better));
    }

    #[test]
    fn given_no_goal_when_comparing_then_the_last_values_are_compared_and_neither_is_better() {
        let compared = compare_metrics(&loss(None, 0.3), &loss(None, 0.25), &[]);

        assert_eq!(
            (compared[0].base, compared[0].other),
            (Some(0.3), Some(0.25))
        );
        assert_eq!(compared[0].better, None);
    }

    #[rstest]
    #[case::declared_by_both(MINIMIZE, MINIMIZE)]
    #[case::declared_by_the_base_alone(MINIMIZE, None)]
    #[case::declared_by_the_other_alone(None, MINIMIZE)]
    fn given_a_goal_when_comparing_series_with_points_then_their_best_values_are_compared(
        #[case] base: Option<MetricGoal>,
        #[case] other: Option<MetricGoal>,
    ) {
        let compared = compare_metrics(&loss(base, 0.3), &loss(other, 0.35), &[]);

        assert_eq!(compared[0].goal, MINIMIZE);
        assert_eq!(
            (compared[0].base, compared[0].other),
            (Some(0.2), Some(0.2))
        );
    }

    #[test]
    fn given_opposite_goals_when_comparing_then_there_is_none_and_the_values_are_the_last() {
        let compared = compare_metrics(&loss(MINIMIZE, 0.3), &loss(MAXIMIZE, 0.35), &[]);

        assert_eq!(compared[0].goal, None);
        assert_eq!(
            (compared[0].base, compared[0].other),
            (Some(0.3), Some(0.35))
        );
        assert_eq!(compared[0].better, None);
    }

    #[rstest]
    #[case::not_a_number(f64::NAN)]
    #[case::infinite(f64::INFINITY)]
    #[case::negative_infinite(f64::NEG_INFINITY)]
    fn given_a_value_that_is_not_finite_when_comparing_then_it_is_kept_without_a_delta_or_a_verdict(
        #[case] value: f64,
    ) {
        let compared = compare_metrics(&scored(MINIMIZE, 0.5), &scored(MINIMIZE, value), &[]);

        assert!(compared[0].other.is_some());
        assert_eq!(compared[0].delta, None);
        assert_eq!(compared[0].better, None);
    }

    #[test]
    fn given_a_series_one_experiment_has_when_comparing_then_the_other_side_is_missing() {
        let compared = compare_metrics(&scored(MINIMIZE, 0.5), &overview(vec![], vec![]), &[]);

        assert_eq!(compared[0].base, Some(0.5));
        assert_eq!(compared[0].other, None);
        assert_eq!(compared[0].delta, None);
        assert_eq!(compared[0].better, None);
    }

    #[test]
    fn given_series_whose_labels_differ_when_comparing_then_each_set_of_labels_is_its_own_row() {
        let base = overview(
            vec![],
            vec![scalar(key("score", &[("split", "test")], None), 0.5)],
        );
        let other = overview(
            vec![],
            vec![scalar(key("score", &[("split", "valid")], None), 0.5)],
        );

        let compared = compare_metrics(&base, &other, &[]);

        let rows: Vec<_> = compared
            .iter()
            .map(|row| (row.labels.clone(), row.base, row.other))
            .collect();
        assert_eq!(
            rows,
            [
                (labels(&[("split", "test")]), Some(0.5), None),
                (labels(&[("split", "valid")]), None, Some(0.5)),
            ]
        );
    }

    #[test]
    fn given_one_series_on_each_side_in_different_activities_when_comparing_then_they_are_a_pair() {
        let base = overview(vec![], vec![scalar(key("score", &[], Some(1)), 0.5)]);
        let other = overview(vec![], vec![scalar(key("score", &[], Some(7)), 0.75)]);

        let compared = compare_metrics(&base, &other, &[]);

        assert_eq!(compared.len(), 1);
        assert_eq!(compared[0].delta, Some(0.25));
        assert_eq!(
            (compared[0].base_activity, compared[0].other_activity),
            (Some(1), Some(7))
        );
    }

    #[test]
    fn given_several_activities_when_comparing_then_only_the_series_without_one_are_a_pair() {
        let base = overview(
            vec![],
            vec![
                scalar(key("score", &[], Some(1)), 0.1),
                scalar(key("score", &[], None), 0.2),
            ],
        );
        let other = overview(
            vec![],
            vec![
                scalar(key("score", &[], None), 0.3),
                scalar(key("score", &[], Some(1)), 0.4),
            ],
        );

        let compared = compare_metrics(&base, &other, &[]);

        let rows: Vec<_> = compared.iter().map(|row| (row.base, row.other)).collect();
        assert_eq!(
            rows,
            [(Some(0.2), Some(0.3)), (Some(0.1), None), (None, Some(0.4))]
        );
    }

    #[rstest]
    #[case::left_out(&[], &["loss"])]
    #[case::unless_named(&["epoch"], &["epoch"])]
    fn given_an_axis_when_comparing_then_it_is_compared_only_when_named(
        #[case] named: &[&str],
        #[case] expected: &[&str],
    ) {
        let run = overview(
            vec![axis("epoch")],
            vec![
                series(key("epoch", &[], None), &[(0, 1.0)]),
                series(key("loss", &[], None), &[(0, 0.5)]),
            ],
        );
        let named: Vec<String> = named.iter().map(ToString::to_string).collect();

        let compared = compare_metrics(&run, &run, &named);

        let metrics: Vec<_> = compared.iter().map(|row| row.metric.as_str()).collect();
        assert_eq!(metrics, expected);
    }

    #[test]
    fn given_named_metrics_when_comparing_then_they_come_in_that_order_without_repeats() {
        let run = overview(
            vec![],
            ["accuracy", "loss", "f1"]
                .map(|name| scalar(key(name, &[], None), 0.5))
                .into(),
        );
        let named = ["loss", "accuracy", "loss"].map(String::from);

        let compared = compare_metrics(&run, &run, &named);

        let metrics: Vec<_> = compared.iter().map(|row| row.metric.as_str()).collect();
        assert_eq!(metrics, ["loss", "accuracy"]);
    }
}
