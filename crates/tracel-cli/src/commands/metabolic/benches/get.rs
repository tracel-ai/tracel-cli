use std::io::{self, Write};

use clap::Args;
use tracel_client::console::metabolic::{
    BenchCardResponse, BenchInstanceResponse, MetabolicNodeBenchWithReportResponse,
};

use super::report::{Analysis, Outcome, ProgramReport, Report};
use super::wording::{ms_text, spread_text};
use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::commands::metabolic::id;
use crate::context::CliContext;
use crate::ui::{Details, Human, Render, Table, size, when};

/// Show a bench, with its report once the node has sent it
#[derive(Args, Debug)]
pub struct GetBench {
    /// Bench id
    #[arg(value_name = "BENCH", value_parser = id::bench)]
    pub bench: String,
}

impl Command for GetBench {
    const NAME: &'static str = "get";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = "The bench, with its `id`, `node_id`, `node_name`, `phase`, `refusal`, `requested_at` and `reported_at`, the `configuration` the node held when it was ordered, and its `report` once the node has sent it. The report is Metabolic's own JSON, whose `report_format` says how to read it.";
    type Scope = Project;
    type Output = MetabolicNodeBenchWithReportResponse;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let cluster = ProjectCluster::find(project, context)?;
        cluster.bench(&self.bench)
    }
}

impl Render for MetabolicNodeBenchWithReportResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        identity(self).write(out)?;
        if let Some(configuration) = &self.configuration {
            writeln!(out)?;
            out.heading("Cards")?;
            cards(&configuration.cards).write(out)?;
            writeln!(out)?;
            out.heading("Programs")?;
            programs(&configuration.instances).write(out)?;
        }
        write_report(self, out)
    }

    fn summary(&self) -> Option<String> {
        let node = self.bench.node_name.as_deref().unwrap_or("The node");
        Some(format!("The bench of {node} is {}.", self.bench.phase))
    }
}

fn identity(bench: &MetabolicNodeBenchWithReportResponse) -> Details {
    let ordered = &bench.bench;
    let details = Details::new()
        .field("Bench", &ordered.id)
        .field("Node", ordered.node_name.as_deref().unwrap_or_default())
        .field("Status", &ordered.phase);
    let details = match &ordered.refusal {
        Some(refusal) => details.field("Refused", &refusal.message),
        None => details,
    };
    details
        .field("Ordered", when(&ordered.requested_at))
        .optional(
            "Ordered by",
            ordered.requested_by.as_ref().map(|user| &user.username),
        )
        .optional("Reported", ordered.reported_at.as_deref().map(when))
        .optional(
            "Release",
            bench
                .configuration
                .as_ref()
                .and_then(|held| held.release.as_deref()),
        )
}

fn cards(cards: &[BenchCardResponse]) -> Table<2> {
    Table::new(["CARD", "MEMORY"])
        .empty("None reported.")
        .rows(cards.iter().map(|card| {
            [
                card.name.clone().unwrap_or_default(),
                card.memory_capacity_bytes.map(size).unwrap_or_default(),
            ]
        }))
}

fn programs(programs: &[BenchInstanceResponse]) -> Table<2> {
    Table::new(["PROGRAM", "MODEL"])
        .empty("None placed.")
        .rows(programs.iter().map(|program| {
            [
                program.name.clone(),
                program
                    .model_version
                    .as_ref()
                    .map(|version| format!("{} v{}", version.model_name, version.version))
                    .unwrap_or_default(),
            ]
        }))
}

/// Write what the report holds, when the bench has one and this release reads its version.
fn write_report(
    bench: &MetabolicNodeBenchWithReportResponse,
    out: &mut Human<'_>,
) -> io::Result<()> {
    if bench.report.is_none() {
        return Ok(());
    }
    match Report::of(bench) {
        Ok(report) => report
            .instances
            .iter()
            .try_for_each(|program| write_program(program, out)),
        Err(error) => {
            writeln!(out)?;
            writeln!(out, "{error} `--json` shows it whole.")
        }
    }
}

fn write_program(program: &ProgramReport, out: &mut Human<'_>) -> io::Result<()> {
    writeln!(out)?;
    out.heading(format!("Report of {}", program.name))?;
    match &program.analysis {
        Analysis::Analyzed { passes } => Table::new(["PASS", "TIME", "SPREAD"])
            .empty("No passes.")
            .rows(passes.iter().map(|pass| match &pass.outcome {
                Outcome::Measured {
                    wall_seconds,
                    spread,
                } => [
                    pass.pass.name(),
                    ms_text(wall_seconds * 1000.0),
                    spread_text(*spread),
                ],
                Outcome::Refused { reason } => [
                    pass.pass.name(),
                    format!("refused: {reason}"),
                    String::new(),
                ],
                Outcome::Unknown => [pass.pass.name(), String::new(), String::new()],
            }))
            .write(out),
        Analysis::Refused { reason } => writeln!(out, "  Refused: {reason}"),
        Analysis::Unknown => writeln!(out, "  Measured in a way this release doesn't read."),
    }
}
