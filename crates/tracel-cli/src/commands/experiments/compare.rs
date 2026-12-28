use std::collections::{BTreeSet, HashMap};
use std::io::{self, Write};

use clap::Args;
use serde::Serialize;
use serde_json::Value;

use super::metric_comparison::{Better, MetricComparison, compare_metrics};
use super::metrics::{by_labels, metric_overview, name_on_activity};
use super::selector::ExperimentSelector;
use crate::command::{Command, Effect, Project};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::{Human, Render, Table, counted, number};

/// Compare two experiments' config, attributes and metrics
///
/// It lists where the two experiments' config and attributes differ, at dotted paths with array
/// indices such as `optimizer.betas[1]`; a key that is empty or holds `.`, `[` or `]` is written
/// `["key"]`. A difference leaves out the side where the path doesn't exist. Comparing an
/// experiment with itself fails with `USAGE`.
///
/// It then pairs their metric series by metric name and labels, for each `--metric`, or else
/// every metric either experiment has but its axes, such as `epoch`. The value compared is the
/// best one when the metric has a goal, the lowest or highest finite value of the series, and
/// otherwise the series' value: the one logged without a step, or else its last one. A metric
/// whose goal one experiment alone declares is judged by it, and one with opposite goals has
/// none.
///
/// `delta` is `other - base`, and `better` is `base`, `other` or `equal` by the goal. Both are
/// null when a side is missing or not finite, and `better` is also null without a goal. When a
/// name and labels have series in several activities, those logged on none are a pair and each
/// of the others stands alone, since activities can't be matched across experiments by their ids.
#[derive(Args, Debug)]
pub struct CompareExperiments {
    /// Experiment number to compare against
    #[arg(value_parser = clap::value_parser!(i32).range(1..))]
    pub base: i32,
    /// Experiment number to compare
    #[arg(value_parser = clap::value_parser!(i32).range(1..))]
    pub other: i32,
    /// Compare this metric; repeat for more
    #[arg(long = "metric", value_name = "NAME", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub metrics: Vec<String>,
}

impl Command for CompareExperiments {
    const NAME: &'static str = "compare";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = Comparison;

    fn check(&self) -> Result<(), CliError> {
        if self.base == self.other {
            return Err(CliError::new(
                ErrorKind::Usage,
                format!("Experiment {} can't be compared with itself.", self.base),
            ));
        }
        Ok(())
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Comparison> {
        let console = project.connect(context)?;
        let base = ExperimentSelector::Number(self.base).find(&console)?;
        let other = ExperimentSelector::Number(self.other).find(&console)?;
        let metrics = compare_metrics(
            &metric_overview(&console, self.base)?,
            &metric_overview(&console, self.other)?,
            &self.metrics,
        );
        let attributes =
            |attributes: HashMap<String, Value>| Value::Object(attributes.into_iter().collect());
        Ok(Comparison {
            base: self.base,
            other: self.other,
            config: diff_json(&base.config, &other.config),
            attributes: diff_json(&attributes(base.attributes), &attributes(other.attributes)),
            metrics,
        })
    }
}

/// A JSON value that differs between two experiments. A side is `None` where the path does
/// not exist, and is then left out of the JSON output.
#[derive(Debug, PartialEq, Serialize)]
pub struct Difference {
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other: Option<Value>,
}

#[derive(Serialize)]
pub struct Comparison {
    pub base: i32,
    pub other: i32,
    pub config: Vec<Difference>,
    pub attributes: Vec<Difference>,
    pub metrics: Vec<MetricComparison>,
}

/// List every path where `base` and `other` differ, depth first with object keys sorted.
/// Objects and arrays are compared member by member; any other change, including a change
/// of type, is one difference holding both values.
fn diff_json(base: &Value, other: &Value) -> Vec<Difference> {
    let mut differences = Vec::new();
    diff_at(String::new(), Some(base), Some(other), &mut differences);
    differences
}

fn diff_at(
    path: String,
    base: Option<&Value>,
    other: Option<&Value>,
    differences: &mut Vec<Difference>,
) {
    match (base, other) {
        (Some(Value::Object(base)), Some(Value::Object(other))) => {
            let keys: BTreeSet<&String> = base.keys().chain(other.keys()).collect();
            for key in keys {
                diff_at(
                    key_path(&path, key),
                    base.get(key),
                    other.get(key),
                    differences,
                );
            }
        }
        (Some(Value::Array(base)), Some(Value::Array(other))) => {
            for index in 0..base.len().max(other.len()) {
                diff_at(
                    format!("{path}[{index}]"),
                    base.get(index),
                    other.get(index),
                    differences,
                );
            }
        }
        _ if base != other => differences.push(Difference {
            path,
            base: base.cloned(),
            other: other.cloned(),
        }),
        _ => {}
    }
}

/// Write the path of `key` under `parent`: `parent.key`, or `parent["key"]` when the key is
/// empty or holds `.`, `[` or `]`.
fn key_path(parent: &str, key: &str) -> String {
    if key.is_empty() || key.contains(['.', '[', ']']) {
        format!("{parent}[{}]", Value::from(key))
    } else if parent.is_empty() {
        key.into()
    } else {
        format!("{parent}.{key}")
    }
}

impl Render for Comparison {
    /// Write each part under its heading, and the metrics of each set of labels under it.
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        for (title, empty, differences) in [
            ("Config differences", "No config differences.", &self.config),
            (
                "Attribute differences",
                "No attribute differences.",
                &self.attributes,
            ),
        ] {
            out.heading(title)?;
            differences_table(differences).empty(empty).write(out)?;
            writeln!(out)?;
        }
        self.write_metrics(out)
    }

    fn summary(&self) -> Option<String> {
        let differences = (self.config.len() + self.attributes.len()) as u64;
        Some(format!(
            "{} between experiments {} and {}.",
            counted(
                differences,
                [
                    "config or attribute difference",
                    "config and attribute differences"
                ]
            ),
            self.base,
            self.other
        ))
    }
}

impl Comparison {
    fn write_metrics(&self, out: &mut Human<'_>) -> io::Result<()> {
        if self.metrics.is_empty() {
            out.heading("Metrics")?;
            return metric_table(Vec::new())
                .empty("No metrics to compare.")
                .write(out);
        }
        let rows = self
            .metrics
            .iter()
            .map(|compared| (&compared.labels, metric_row(compared)));
        for (position, (labels, rows)) in by_labels(rows).enumerate() {
            if position > 0 {
                writeln!(out)?;
            }
            match labels.is_empty() {
                true => out.heading("Metrics")?,
                false => out.heading(format!("Metrics ({labels})"))?,
            }
            metric_table(rows).write(out)?;
        }
        Ok(())
    }
}

fn metric_table(rows: Vec<[String; 5]>) -> Table<5> {
    Table::new(["METRIC", "BASE", "OTHER", "DELTA", "BETTER"]).rows(rows)
}

fn metric_row(compared: &MetricComparison) -> [String; 5] {
    let value = |value: Option<f64>| value.map(number).unwrap_or_default();
    let activity = match (compared.base, compared.other) {
        (Some(_), Some(_)) => None,
        _ => compared.base_activity.or(compared.other_activity),
    };
    [
        name_on_activity(&compared.metric, activity),
        value(compared.base),
        value(compared.other),
        compared
            .delta
            .map(|delta| {
                let sign = if delta > 0.0 { "+" } else { "" };
                format!("{sign}{}", number(delta))
            })
            .unwrap_or_default(),
        compared
            .better
            .map(Better::text)
            .unwrap_or_default()
            .to_string(),
    ]
}

fn differences_table(differences: &[Difference]) -> Table<3> {
    let value = |value: Option<&Value>| value.map(Value::to_string).unwrap_or_default();
    Table::new(["PATH", "BASE", "OTHER"])
        .shrink("BASE")
        .shrink("OTHER")
        .rows(differences.iter().map(|difference| {
            [
                difference.path.clone(),
                value(difference.base.as_ref()),
                value(difference.other.as_ref()),
            ]
        }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn difference(path: &str, base: Option<Value>, other: Option<Value>) -> Difference {
        Difference {
            path: path.into(),
            base,
            other,
        }
    }

    #[test]
    fn given_equal_configs_when_comparing_them_then_there_are_no_differences() {
        let config = json!({"optimizer": {"lr": 0.01, "betas": [0.9, 0.999]}, "seed": 1});

        let differences = diff_json(&config, &config.clone());

        assert_eq!(differences, []);
    }

    #[test]
    fn given_a_changed_nested_field_when_comparing_configs_then_its_dotted_path_has_both_values() {
        let base = json!({"optimizer": {"name": "adam", "lr": 0.01}});
        let other = json!({"optimizer": {"name": "adam", "lr": 0.001}});

        let differences = diff_json(&base, &other);

        assert_eq!(
            differences,
            [difference(
                "optimizer.lr",
                Some(json!(0.01)),
                Some(json!(0.001))
            )]
        );
    }

    #[test]
    fn given_a_field_only_one_config_has_when_comparing_them_then_the_other_side_is_missing() {
        let base = json!({"seed": 1, "old": true});
        let other = json!({"seed": 1, "new": null});

        let differences = diff_json(&base, &other);

        assert_eq!(
            differences,
            [
                difference("new", None, Some(json!(null))),
                difference("old", Some(json!(true)), None),
            ]
        );
    }

    #[test]
    fn given_arrays_when_comparing_configs_then_items_compare_by_index() {
        let base = json!({"layers": [64, 32, 16]});
        let other = json!({"layers": [64, 8]});

        let differences = diff_json(&base, &other);

        assert_eq!(
            differences,
            [
                difference("layers[1]", Some(json!(32)), Some(json!(8))),
                difference("layers[2]", Some(json!(16)), None),
            ]
        );
    }

    #[test]
    fn given_a_field_whose_type_changed_when_comparing_configs_then_it_is_one_difference() {
        let base = json!({"schedule": "cosine"});
        let other = json!({"schedule": {"kind": "cosine"}});

        let differences = diff_json(&base, &other);

        assert_eq!(
            differences,
            [difference(
                "schedule",
                Some(json!("cosine")),
                Some(json!({"kind": "cosine"}))
            )]
        );
    }

    #[test]
    fn given_a_key_a_dotted_path_would_misread_when_comparing_configs_then_it_is_quoted() {
        let base = json!({"outer": {"a.b": 1}});
        let other = json!({"outer": {"a.b": 2}});

        let differences = diff_json(&base, &other);

        assert_eq!(differences[0].path, r#"outer["a.b"]"#);
    }
}
