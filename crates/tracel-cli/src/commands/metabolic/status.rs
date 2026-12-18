use std::io::{self, Write};

use clap::Args;
use serde::Serialize;
use tracel_client::console::metabolic::MetabolicNodeResponse;

use super::attention::Attention;
use super::cluster::ProjectCluster;
use super::placement::{NodeNames, Placed};
use super::wording::phase_name;
use crate::command::{Command, Effect, Project};
use crate::context::CliContext;
use crate::ui::{Details, Human, Render, Table};

/// Show what the cluster serves, and what does not and why
///
/// What needs `attention` is listed with faulted programs first, then stalled ones, then nodes
/// that are offline, failed to upgrade or refused to lend their cards. Each item's `kind` is
/// `faulted`, `stalled`, `offline`, `upgrade_failed` or `lending_refused`, and it names the
/// `node` it is about.
#[derive(Args, Debug)]
pub struct ShowStatus;

#[derive(Serialize)]
pub struct ClusterStatus {
    #[serde(skip)]
    pub project: String,
    pub cluster: String,
    pub url: String,
    pub attention: Vec<Attention>,
    pub nodes: Vec<MetabolicNodeResponse>,
}

impl Command for ShowStatus {
    const NAME: &'static str = "status";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = ClusterStatus;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<ClusterStatus> {
        let cluster = ProjectCluster::find(project, context)?;
        let nodes = cluster.nodes()?;
        Ok(ClusterStatus {
            project: cluster.project().to_string(),
            cluster: cluster.name().into(),
            url: cluster.url().into(),
            attention: Attention::of(&nodes),
            nodes,
        })
    }
}

impl Render for ClusterStatus {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Details::new()
            .field("Cluster", &self.cluster)
            .field("URL", &self.url)
            .write(out)?;
        writeln!(out)?;
        let names = NodeNames::of(&self.nodes);
        Table::new(["NODE", "STATUS", "PROGRAM", "PHASE", "CARDS"])
            .empty("No nodes yet.")
            .rows(self.nodes.iter().flat_map(|node| rows(node, &names)))
            .write(out)?;
        if !self.attention.is_empty() {
            writeln!(out)?;
        }
        self.attention
            .iter()
            .try_for_each(|attention| writeln!(out, "{attention}"))
    }

    fn summary(&self) -> Option<String> {
        let project = &self.project;
        Some(match (self.attention.is_empty(), self.nodes.is_empty()) {
            (false, _) => format!("{project} needs attention."),
            (true, true) => format!("{project}'s cluster has no nodes yet."),
            (true, false) => format!("Nothing needs attention in {project}."),
        })
    }
}

/// A row for each instance on `node`, or one for the node alone when it has none.
fn rows(node: &MetabolicNodeResponse, names: &NodeNames) -> Vec<[String; 5]> {
    let row = |program, phase, cards| {
        [
            node.name.clone(),
            node.status.to_string(),
            program,
            phase,
            cards,
        ]
    };
    let placed: Vec<Placed<'_>> = Placed::on(node).collect();
    match placed.as_slice() {
        [] => vec![row(String::new(), String::new(), String::new())],
        placed => placed
            .iter()
            .map(|placed| {
                row(
                    placed.instance.name.clone(),
                    phase_name(placed.instance.phase.as_ref()),
                    names.cards(placed.group).join(", "),
                )
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::metabolic::{InstancePhase, NodeStatus};

    use super::*;
    use crate::commands::metabolic::sample::{instance, node, serving};

    fn status(attention: Vec<Attention>, nodes: Vec<MetabolicNodeResponse>) -> ClusterStatus {
        ClusterStatus {
            project: "acme/chat".into(),
            cluster: "main".into(),
            url: "https://example.com".into(),
            attention,
            nodes,
        }
    }

    #[rstest]
    #[case::needs_attention(
        vec![Attention::Offline { node: "gpu-1".into(), last_seen_at: "x".into(), only_here: vec![] }],
        vec![node("gpu-1", NodeStatus::Offline)],
        "acme/chat needs attention."
    )]
    #[case::no_nodes(vec![], vec![], "acme/chat's cluster has no nodes yet.")]
    #[case::all_well(
        vec![],
        vec![node("gpu-1", NodeStatus::Online)],
        "Nothing needs attention in acme/chat."
    )]
    fn given_a_cluster_when_summarising_its_status_then_it_says_whether_anything_needs_attention(
        #[case] attention: Vec<Attention>,
        #[case] nodes: Vec<MetabolicNodeResponse>,
        #[case] expected: &str,
    ) {
        let summary = status(attention, nodes).summary();

        assert_eq!(summary.as_deref(), Some(expected));
    }

    #[test]
    fn given_a_node_without_instances_when_listing_its_rows_then_it_has_one_row_of_its_own() {
        let idle = node("gpu-1", NodeStatus::Online);

        let rows = rows(&idle, &NodeNames::of(&[]));

        assert_eq!(
            rows,
            [[
                "gpu-1".to_string(),
                "online".into(),
                "".into(),
                "".into(),
                "".into()
            ]]
        );
    }

    #[test]
    fn given_a_node_with_instances_when_listing_its_rows_then_each_instance_has_a_row() {
        let busy = serving(
            node("gpu-1", NodeStatus::Online),
            [
                instance("support", InstancePhase::Ready),
                instance("triage", InstancePhase::LoadingWeights),
            ],
        );

        let rows = rows(&busy, &NodeNames::of(&[]));

        let programs: Vec<(&str, &str)> = rows
            .iter()
            .map(|row| (row[2].as_str(), row[3].as_str()))
            .collect();
        assert_eq!(
            programs,
            [("support", "ready"), ("triage", "loading weights")]
        );
    }
}
