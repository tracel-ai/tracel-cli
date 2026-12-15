use std::io::{self, Write};

use clap::Args;
use serde::Serialize;
use tracel_client::console::metabolic::MetabolicNodeResponse;

use super::attention::{Attention, attention};
use super::cluster::find_cluster;
use super::placement::{NodeNames, phase_name, placed_on};
use crate::command::{Command, Effect, Project};
use crate::context::CliContext;
use crate::ui::{Details, Human, Render, Table};

/// Show what the cluster serves, and what does not and why
#[derive(Args, Debug)]
pub struct ShowStatus;

/// The cluster, its nodes with what they serve, and what needs attention.
#[derive(Serialize)]
pub struct ClusterStatus {
    #[serde(skip)]
    project: String,
    cluster: String,
    url: String,
    attention: Vec<Attention>,
    nodes: Vec<MetabolicNodeResponse>,
}

impl Command for ShowStatus {
    const NAME: &'static str = "status";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = ClusterStatus;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<ClusterStatus> {
        let console = project.connect(context)?;
        let cluster = find_cluster(&console, context)?;
        let nodes = console.ask(|_, _| cluster.nodes())?;
        Ok(ClusterStatus {
            project: console.project().to_string(),
            cluster: cluster.name().into(),
            url: cluster.url().into(),
            attention: attention(&nodes),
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
    let rows: Vec<[String; 5]> = placed_on(node)
        .map(|placed| {
            [
                node.name.clone(),
                node.status.to_string(),
                placed.instance.name.clone(),
                phase_name(placed.instance.phase.as_ref()),
                names.cards(placed.group).join(", "),
            ]
        })
        .collect();
    if rows.is_empty() {
        let none = || "-".to_string();
        return vec![[
            node.name.clone(),
            node.status.to_string(),
            none(),
            none(),
            none(),
        ]];
    }
    rows
}
