//! What commands say about an experiment's metrics: reading where they stand, and writing a
//! series, one metric with one set of labels and at most one activity.

use std::collections::BTreeMap;

use clap::Args;
use tracel_client::MetricGoal;
use tracel_client::console::experiment::response::{
    MetricDefinitionResponse, MetricOverviewResponse, SeriesKeyResponse,
};

use crate::commands::experiments::experiment;
use crate::console::ProjectConsole;

/// The steps of a metric to read, both ends included, or every step without them.
#[derive(Args, Clone, Copy, Debug)]
pub struct Steps {
    /// Read from this step
    #[arg(long, value_name = "STEP")]
    pub from: Option<u64>,
    /// Read up to this step
    #[arg(long, value_name = "STEP")]
    pub to: Option<u64>,
}

/// The definition of each metric of experiment `num`, and where each of its series stands.
pub fn metric_overview(
    console: &ProjectConsole<'_>,
    num: i32,
) -> anyhow::Result<MetricOverviewResponse> {
    console.find(experiment(num), |client, project| {
        client.get_metric_overview(&project.namespace, &project.name, num)
    })
}

/// The definition of the metric `name`, when it has one.
pub fn definition_of<'a>(
    definitions: &'a [MetricDefinitionResponse],
    name: &str,
) -> Option<&'a MetricDefinitionResponse> {
    definitions
        .iter()
        .find(|definition| definition.name == name)
}

pub fn goal_text(goal: MetricGoal) -> &'static str {
    match goal {
        MetricGoal::Minimize => "minimize",
        MetricGoal::Maximize => "maximize",
    }
}

/// The labels of a series and its activity, such as "split=valid (activity 3)", or nothing.
pub fn labels_text(labels: &BTreeMap<String, String>, activity: Option<u64>) -> String {
    let labels = labels
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join(", ");
    match activity {
        None => labels,
        Some(activity) if labels.is_empty() => format!("activity {activity}"),
        Some(activity) => format!("{labels} (activity {activity})"),
    }
}

/// Rows grouped by the labels of their series, each group with its labels written out, or
/// nothing for the group without any. Groups of fewer labels come first, and the rows of a
/// group keep their order.
pub fn by_labels<'a, T>(
    rows: impl IntoIterator<Item = (&'a BTreeMap<String, String>, T)>,
) -> impl Iterator<Item = (String, Vec<T>)> {
    let mut groups = BTreeMap::<_, Vec<T>>::new();
    for (labels, row) in rows {
        groups.entry((labels.len(), labels)).or_default().push(row);
    }
    groups
        .into_iter()
        .map(|((_, labels), rows)| (labels_text(labels, None), rows))
}

/// A metric's name with the activity its series was logged on, such as "loss (activity 3)".
pub fn name_on_activity(name: &str, activity: Option<u64>) -> String {
    match activity {
        None => name.to_string(),
        Some(activity) => format!("{name} (activity {activity})"),
    }
}

/// What a series is called above its points, such as "loss (split=train)".
pub fn series_title(key: &SeriesKeyResponse) -> String {
    let labels = labels_text(&key.labels, key.activity);
    match labels.is_empty() {
        true => key.name.clone(),
        false => format!("{} ({labels})", key.name),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::commands::experiments::metrics::sample::labels;

    #[rstest]
    #[case::nothing(&[], None, "")]
    #[case::labels_in_key_order(&[("split", "train"), ("aggregate", "epoch")], None, "aggregate=epoch, split=train")]
    #[case::an_activity(&[], Some(3), "activity 3")]
    #[case::labels_and_an_activity(&[("split", "valid")], Some(3), "split=valid (activity 3)")]
    fn given_the_identity_of_a_series_when_writing_its_labels_then_they_name_its_activity_too(
        #[case] pairs: &[(&str, &str)],
        #[case] activity: Option<u64>,
        #[case] expected: &str,
    ) {
        let text = labels_text(&labels(pairs), activity);

        assert_eq!(text, expected);
    }

    #[rstest]
    #[case::without_labels(&[], "loss")]
    #[case::with_labels(&[("split", "valid")], "loss (split=valid)")]
    fn given_a_series_when_naming_it_then_its_labels_follow_its_metric(
        #[case] pairs: &[(&str, &str)],
        #[case] expected: &str,
    ) {
        let key = SeriesKeyResponse {
            name: "loss".into(),
            labels: labels(pairs),
            activity: None,
        };

        let title = series_title(&key);

        assert_eq!(title, expected);
    }

    #[test]
    fn given_rows_of_the_same_labels_when_grouping_them_then_they_share_a_group_in_their_order() {
        let train = labels(&[("split", "train")]);
        let valid = labels(&[("split", "valid")]);

        let groups: Vec<_> =
            by_labels([(&train, "loss"), (&valid, "loss"), (&train, "accuracy")]).collect();

        assert_eq!(
            groups,
            [
                ("split=train".to_string(), vec!["loss", "accuracy"]),
                ("split=valid".to_string(), vec!["loss"]),
            ]
        );
    }

    #[test]
    fn given_several_label_sets_when_grouping_their_rows_then_fewer_labels_come_first() {
        let none = labels(&[]);
        let train = labels(&[("split", "train")]);
        let epochs = labels(&[("split", "train"), ("aggregate", "epoch")]);

        let order: Vec<_> = by_labels([(&epochs, ()), (&train, ()), (&none, ())])
            .map(|(labels, _)| labels)
            .collect();

        assert_eq!(order, ["", "split=train", "aggregate=epoch, split=train"]);
    }
}
