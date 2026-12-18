use std::io;

use clap::Args;
use tracel_client::console::metabolic::MetabolicListedNodeBenchResponse;

use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::{BENCHES_PER_PAGE_MOST, ProjectCluster};
use crate::context::CliContext;
use crate::ui::{Human, Listed, Paging, Render, Table, when};

/// List the cluster's benches, newest first
#[derive(Args, Debug)]
#[command(mut_arg("limit", |limit| {
    limit
        .help("Show this many per page, at most 50")
        .value_parser(clap::value_parser!(u32).range(1..=i64::from(BENCHES_PER_PAGE_MOST)))
}))]
pub struct ListBenches {
    #[command(flatten)]
    pub paging: Paging,
}

impl Command for ListBenches {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = "The cluster's benches, newest first, in `items` with their `total`. Each is a bench with the `configuration` the node held when it was ordered, and no report.";
    type Scope = Project;
    type Output = Listed<MetabolicListedNodeBenchResponse>;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let cluster = ProjectCluster::find(project, context)?;
        cluster.benches(self.paging.page())
    }
}

impl Render for Listed<MetabolicListedNodeBenchResponse> {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["BENCH", "NODE", "STATUS", "RELEASE", "PROGRAMS", "ORDERED"])
            .shrink("PROGRAMS")
            .rows(self.items.iter().map(row))
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(self.tally(["bench", "benches"], "No benches in this cluster yet."))
    }
}

fn row(listed: &MetabolicListedNodeBenchResponse) -> [String; 6] {
    let bench = &listed.bench;
    let configuration = listed.configuration.as_ref();
    let programs: Vec<&str> = configuration
        .map(|held| {
            held.instances
                .iter()
                .map(|program| program.name.as_str())
                .collect()
        })
        .unwrap_or_default();
    [
        bench.id.clone(),
        bench.node_name.clone().unwrap_or_default(),
        bench.phase.to_string(),
        configuration
            .and_then(|held| held.release.clone())
            .unwrap_or_default(),
        programs.join(", "),
        when(&bench.requested_at),
    ]
}

#[cfg(test)]
mod tests {
    use tracel_client::console::metabolic::{
        BenchConfigurationSummaryResponse, BenchInstanceSummaryResponse,
    };

    use super::*;
    use crate::commands::metabolic::sample::listed_bench;

    #[test]
    fn given_a_bench_recorded_with_its_configuration_when_listing_it_then_the_row_names_its_release_and_programs()
     {
        let mut listed = listed_bench("bench-1", "gpu-1", true);
        listed.configuration = Some(BenchConfigurationSummaryResponse {
            release: Some("v0.3.17".into()),
            instances: ["support", "triage"]
                .map(|name| BenchInstanceSummaryResponse { name: name.into() })
                .to_vec(),
        });

        let row = row(&listed);

        assert_eq!(
            [&row[0], &row[1], &row[2], &row[3], &row[4]],
            ["bench-1", "gpu-1", "reported", "v0.3.17", "support, triage"]
        );
    }

    #[test]
    fn given_a_bench_recorded_without_its_configuration_when_listing_it_then_its_release_and_programs_are_empty()
     {
        let listed = listed_bench("bench-1", "gpu-1", false);

        let row = row(&listed);

        assert_eq!([&row[3], &row[4]], ["", ""]);
    }
}
