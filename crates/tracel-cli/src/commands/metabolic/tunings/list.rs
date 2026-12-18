use std::io;

use clap::Args;

use super::cluster_tuning::ClusterTuning;
use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::context::CliContext;
use crate::ui::{Human, Listed, Render, Table, list_summary, size, when};

/// What the table says of a tuning that a node of another cluster recorded.
const ANOTHER_CLUSTER: &str = "another cluster";

/// List the cluster's tunings, newest first
///
/// A tuning is what a node learned by measuring a program's kernels on some cards, so that the
/// next load of that program on those cards starts without measuring again. The Tracel Console
/// keeps them for the whole organization, and this lists the ones that loads of the cluster's
/// programs were built from.
///
/// `programs` are the cluster's programs it was built for, and `loaded_on` the cluster's nodes
/// whose last load of a program was built from it. `tuned_by_name` is the node that recorded it,
/// and is null when that node is not one of the cluster's. `tunes_bytes` is the size of its
/// tunes, gzipped.
#[derive(Args, Debug)]
pub struct ListTunings;

impl Command for ListTunings {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = "The cluster's tunings, newest first, in `items` with their `total`, each with its `id`, `node_version`, `program`, `hardware`, `described`, `tuned_by`, `tuned_at`, `tunes_bytes` (gzipped), `built_by` and `loaded_by`, and the `programs`, `tuned_by_name` and `loaded_on` that name them in this cluster.";
    type Scope = Project;
    type Output = Listed<ClusterTuning>;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let cluster = ProjectCluster::find(project, context)?;
        let nodes = cluster.nodes()?;
        let programs = cluster.programs()?;
        let tunings: Vec<ClusterTuning> = cluster
            .tunings()?
            .into_iter()
            .map(|tuning| ClusterTuning::of(tuning, &nodes, &programs))
            .collect();
        Ok(tunings.into())
    }
}

impl Render for Listed<ClusterTuning> {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new([
            "TUNING", "PROGRAMS", "HARDWARE", "RELEASE", "TUNED BY", "TUNED", "STORED",
        ])
        .shrink("PROGRAMS")
        .shrink("HARDWARE")
        .rows(self.items.iter().map(row))
        .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(list_summary(
            self.items.len(),
            self.total,
            ["tuning", "tunings"],
            "No tunings yet.",
        ))
    }
}

fn row(listed: &ClusterTuning) -> [String; 7] {
    let tuning = &listed.tuning;
    [
        tuning.id.clone(),
        listed.programs.join(", "),
        listed.hardware().join(", "),
        tuning.node_version.clone(),
        listed
            .tuned_by_name
            .clone()
            .unwrap_or_else(|| ANOTHER_CLUSTER.into()),
        when(&tuning.tuned_at),
        size(tuning.tunes_bytes),
    ]
}
