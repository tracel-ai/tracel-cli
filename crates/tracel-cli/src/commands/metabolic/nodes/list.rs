use std::io;

use clap::Args;
use tracel_client::console::metabolic::MetabolicNodeResponse;

use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::find_cluster;
use crate::commands::metabolic::placement::placed_on;
use crate::context::CliContext;
use crate::ui::{Human, Listed, Render, Table, list_summary, when};

/// List the cluster's nodes and what they serve
#[derive(Args, Debug)]
pub struct ListNodes;

impl Command for ListNodes {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = Listed<MetabolicNodeResponse>;

    fn run(
        self,
        project: Project,
        context: &CliContext,
    ) -> anyhow::Result<Listed<MetabolicNodeResponse>> {
        let console = project.connect(context)?;
        let cluster = find_cluster(&console, context)?;
        Ok(console.ask(|_, _| cluster.nodes())?.into())
    }
}

impl Render for Listed<MetabolicNodeResponse> {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["NODE", "STATUS", "CARDS", "PROGRAMS", "LAST SEEN"])
            .shrink("PROGRAMS")
            .rows(self.items.iter().map(|node| {
                let cards = node.facts.as_ref().map(|facts| facts.cards.len());
                let programs: Vec<String> = placed_on(node)
                    .map(|placed| placed.instance.name.clone())
                    .collect();
                [
                    node.name.clone(),
                    node.status.to_string(),
                    cards.map_or_else(|| "-".into(), |cards| cards.to_string()),
                    if programs.is_empty() {
                        "-".into()
                    } else {
                        programs.join(", ")
                    },
                    node.last_seen_at
                        .as_deref()
                        .map_or_else(|| "-".into(), when),
                ]
            }))
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(list_summary(
            self.items.len(),
            self.total,
            ["node", "nodes"],
            "No nodes in this cluster yet.",
        ))
    }
}
