use super::get::GetExperimentMetric;
use super::list::ListExperimentMetrics;
use super::points::ShowExperimentMetricPoints;
use crate::command::Group;

pub fn group() -> Group {
    Group::new("metrics", "List an experiment's metrics, or show one")
        .command::<ListExperimentMetrics>()
        .command::<GetExperimentMetric>()
        .command::<ShowExperimentMetricPoints>()
}
