//! Metrics for the tests of several modules.

use std::collections::BTreeMap;

use tracel_client::MetricGoal;
use tracel_client::console::experiment::response::{
    MetricDefinitionResponse, ObservationResponse, SeriesKeyResponse, SeriesOverviewResponse,
    SeriesStatisticsResponse,
};

pub fn labels(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

pub fn key(name: &str, pairs: &[(&str, &str)], activity: Option<u64>) -> SeriesKeyResponse {
    SeriesKeyResponse {
        name: name.into(),
        labels: labels(pairs),
        activity,
    }
}

/// A series with no goal that logged `points`, each a step and a value, in step order.
pub fn series(key: SeriesKeyResponse, points: &[(u64, f64)]) -> SeriesOverviewResponse {
    let observed = |&(step, value): &(u64, f64)| ObservationResponse { step, value };
    let finite = || points.iter().filter(|(_, value)| value.is_finite());
    let by_value = |a: &&(u64, f64), b: &&(u64, f64)| a.1.total_cmp(&b.1);
    let last = points.last().expect("a series with points has a last one");
    SeriesOverviewResponse {
        key,
        value: Some(last.1),
        best: None,
        statistics: Some(SeriesStatisticsResponse {
            points: points.len() as u64,
            non_finite_points: (points.len() - finite().count()) as u64,
            first: observed(&points[0]),
            last: observed(last),
            lowest: finite().min_by(by_value).map(observed),
            highest: finite().max_by(by_value).map(observed),
        }),
    }
}

/// A series whose only value was logged without a step.
pub fn scalar(key: SeriesKeyResponse, value: f64) -> SeriesOverviewResponse {
    SeriesOverviewResponse {
        key,
        value: Some(value),
        best: None,
        statistics: None,
    }
}

pub fn definition(name: &str, goal: Option<MetricGoal>) -> MetricDefinitionResponse {
    MetricDefinitionResponse {
        name: name.into(),
        description: None,
        unit: None,
        goal,
        axis: false,
    }
}

pub fn axis(name: &str) -> MetricDefinitionResponse {
    MetricDefinitionResponse {
        axis: true,
        ..definition(name, None)
    }
}
