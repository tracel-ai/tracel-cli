use std::io::{self, Write};

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use tracel_client::console::metabolic::MetabolicListedNodeBenchResponse;

use super::comparison::{Comparison, PassComparison, ProgramComparison, ReportedBench};
use super::create::CreateBench;
use super::wording::ms_text;
use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::{Human, Listed, Render, Table, counted};

/// Compare the last two benches of a node
///
/// Sets the passes of the node's two newest benches that have a report side by side, with the
/// time each measured and how it changed. A node with fewer than two benches with a report
/// fails with `NOT_FOUND`.
///
/// A change no larger than the spread of the samples is not called a change, since it may be
/// noise: its `change_percent` stays, `within_spread` is true, and the table says "within
/// spread". The spread of a pass is its slowest sample over its fastest, and a change is within
/// spread when the slower time over the faster one is no more than the larger spread of the two
/// benches. A pass measured once on both sides has no spread, so it is never within it.
///
/// The Tracel Console keeps each report as the node sent it, and the CLI reads version 1 of it.
/// A report of another version fails with `UPDATE_REQUIRED`, and `metabolic benches get --json`
/// still shows it whole.
#[derive(Args, Debug)]
pub struct CompareBenches {
    /// Node name or id
    #[arg(value_name = "NODE", value_parser = NonEmptyStringValueParser::new())]
    pub node: String,
}

impl Command for CompareBenches {
    const NAME: &'static str = "compare";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = "The `node`, its `before` and `after` benches with their `id` and `release`, and the `programs` they measured. Each program has its `passes`, each with the `before_ms` and `after_ms` that its bench measured, the `change_percent` between them, and whether the change is `within_spread`. A pass that the node refused has the reason as `before_refused` or `after_refused`.";
    type Scope = Project;
    type Output = Comparison;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let cluster = ProjectCluster::find(project, context)?;
        let nodes = cluster.nodes()?;
        let node = cluster.pick_node(nodes, &self.node)?;
        let newest = two_newest(cluster.bench_pages(), &node.id)?;
        let [after, before] = <[_; 2]>::try_from(newest)
            .map_err(|found| too_few(&node.name, found.len(), context))?;
        let before = ReportedBench::read(&cluster.bench(&before.bench.id)?)?;
        let after = ReportedBench::read(&cluster.bench(&after.bench.id)?)?;
        Ok(Comparison::between(&node.name, &before, &after))
    }
}

impl Render for Comparison {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        for (position, program) in self.programs.iter().enumerate() {
            if position > 0 {
                writeln!(out)?;
            }
            out.heading(self.heading(program))?;
            write_program(program, out)?;
        }
        Ok(())
    }

    fn summary(&self) -> Option<String> {
        Some(format!("Compared the last two benches of {}.", self.node))
    }
}

fn write_program(program: &ProgramComparison, out: &mut Human<'_>) -> io::Result<()> {
    program
        .notes
        .iter()
        .try_for_each(|note| writeln!(out, "  {note}"))?;
    Table::new(["PASS", "BEFORE", "AFTER", "CHANGE"])
        .empty("No passes to compare.")
        .rows(program.passes.iter().map(row))
        .write(out)
}

fn row(pass: &PassComparison) -> [String; 4] {
    [
        pass.pass.clone(),
        time_text(pass.before_ms, pass.before_refused.as_ref()),
        time_text(pass.after_ms, pass.after_refused.as_ref()),
        pass.change_text(),
    ]
}

fn time_text(ms: Option<f64>, refused: Option<&String>) -> String {
    match (ms, refused) {
        (Some(ms), _) => ms_text(ms),
        (None, Some(_)) => "refused".to_string(),
        (None, None) => String::new(),
    }
}

/// The two newest benches of the node `node_id` that have a report, the newest first, reading
/// no page past the one that holds the second.
fn two_newest(
    pages: impl Iterator<Item = anyhow::Result<Listed<MetabolicListedNodeBenchResponse>>>,
    node_id: &str,
) -> anyhow::Result<Vec<MetabolicListedNodeBenchResponse>> {
    pages
        .flat_map(|page| match page {
            Ok(listed) => listed.items.into_iter().map(Ok).collect(),
            Err(error) => vec![Err(error)],
        })
        .filter(|listed| {
            listed
                .as_ref()
                .map_or(true, |listed| reported_on(listed, node_id))
        })
        .take(2)
        .collect()
}

fn reported_on(listed: &MetabolicListedNodeBenchResponse, node_id: &str) -> bool {
    listed.bench.node_id == node_id && listed.bench.report_format.is_some()
}

/// The error for a node with `found` benches that have a report, when a comparison needs two.
fn too_few(node: &str, found: usize, context: &CliContext) -> CliError {
    CliError::new(
        ErrorKind::NotFound,
        format!(
            "{node} has {} with a report, and a comparison needs two.",
            counted(found as u64, ["bench", "benches"])
        ),
    )
    .with_hint(format!(
        "Run one with `{}`.",
        context.command::<CreateBench>(&[node, "--wait"])
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::metabolic::sample::listed_bench;
    use crate::error::{ErrorReport, classify};
    use crate::test_support::context;

    fn ids(found: &[MetabolicListedNodeBenchResponse]) -> Vec<&str> {
        found
            .iter()
            .map(|listed| listed.bench.id.as_str())
            .collect()
    }

    fn page(
        benches: Vec<MetabolicListedNodeBenchResponse>,
    ) -> anyhow::Result<Listed<MetabolicListedNodeBenchResponse>> {
        Ok(Listed::from(benches))
    }

    #[test]
    fn given_benches_of_two_nodes_when_choosing_two_then_they_are_the_newest_of_the_node_with_a_report()
     {
        let pages = vec![
            page(vec![
                listed_bench("bench-5", "gpu-2", true),
                listed_bench("bench-4", "gpu-1", false),
                listed_bench("bench-3", "gpu-1", true),
            ]),
            page(vec![
                listed_bench("bench-2", "gpu-1", true),
                listed_bench("bench-1", "gpu-1", true),
            ]),
        ];

        let found = two_newest(pages.into_iter(), "id-of-gpu-1").unwrap();

        assert_eq!(ids(&found), ["bench-3", "bench-2"]);
    }

    #[test]
    fn given_two_found_on_a_page_when_choosing_two_then_the_next_page_is_not_read() {
        let pages = vec![
            page(vec![
                listed_bench("bench-3", "gpu-1", true),
                listed_bench("bench-2", "gpu-1", true),
            ]),
            Err(anyhow::anyhow!("the next page was read")),
        ];

        let found = two_newest(pages.into_iter(), "id-of-gpu-1").unwrap();

        assert_eq!(ids(&found), ["bench-3", "bench-2"]);
    }

    #[test]
    fn given_fewer_than_two_with_a_report_when_choosing_two_then_those_found_are_returned() {
        let pages = vec![page(vec![
            listed_bench("bench-2", "gpu-1", false),
            listed_bench("bench-1", "gpu-1", true),
        ])];

        let found = two_newest(pages.into_iter(), "id-of-gpu-1").unwrap();

        assert_eq!(ids(&found), ["bench-1"]);
    }

    #[test]
    fn given_a_page_that_fails_before_two_are_found_when_choosing_two_then_it_fails() {
        let pages = vec![
            page(vec![listed_bench("bench-1", "gpu-1", true)]),
            Err(anyhow::anyhow!("the page was lost")),
        ];

        let error = two_newest(pages.into_iter(), "id-of-gpu-1").unwrap_err();

        assert!(error.to_string().contains("the page was lost"), "{error}");
    }

    #[test]
    fn given_a_node_with_too_few_reports_when_saying_so_then_it_is_not_found_and_the_hint_orders_a_bench()
     {
        let context = context(&["--project", "acme/chat"]);

        let error = too_few("gpu-1", 1, &context);

        let error = anyhow::Error::new(error);
        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::NotFound);
        assert!(report.message.contains("1 bench"), "{}", report.message);
        assert!(
            report
                .hint
                .unwrap()
                .contains("tracel metabolic benches create gpu-1 --wait --project acme/chat")
        );
    }
}
