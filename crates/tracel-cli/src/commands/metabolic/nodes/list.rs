use std::io;

use clap::Args;
use tracel_client::console::metabolic::MetabolicNodeResponse;

use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::commands::metabolic::placement::Placed;
use crate::commands::metabolic::wording::last_seen_text;
use crate::context::CliContext;
use crate::ui::{Human, Listed, Render, Table, list_summary};

/// List the cluster's nodes and what they serve
#[derive(Args, Debug)]
pub struct ListNodes;

impl Command for ListNodes {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str =
        "The cluster's nodes, as the Tracel Console describes them, in `items` with their `total`.";
    type Scope = Project;
    type Output = Listed<MetabolicNodeResponse>;

    fn run(
        self,
        project: Project,
        context: &CliContext,
    ) -> anyhow::Result<Listed<MetabolicNodeResponse>> {
        let cluster = ProjectCluster::find(project, context)?;
        Ok(cluster.nodes()?.into())
    }
}

impl Render for Listed<MetabolicNodeResponse> {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["NODE", "STATUS", "CARDS", "PROGRAMS", "LAST SEEN"])
            .shrink("PROGRAMS")
            .rows(self.items.iter().map(row))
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

fn row(node: &MetabolicNodeResponse) -> [String; 5] {
    let cards = node.facts.as_ref().map(|facts| facts.cards.len());
    let programs: Vec<String> = Placed::on(node)
        .map(|placed| placed.instance.name.clone())
        .collect();
    [
        node.name.clone(),
        node.status.to_string(),
        cards.map(|cards| cards.to_string()).unwrap_or_default(),
        programs.join(", "),
        last_seen_text(node),
    ]
}

#[cfg(test)]
mod tests {
    use tracel_client::console::metabolic::{InstancePhase, NodeFactsResponse, NodeStatus};

    use super::*;
    use crate::commands::metabolic::sample::{instance, node, serving};

    #[test]
    fn given_a_node_that_reported_its_cards_and_serves_programs_when_listing_it_then_the_row_counts_and_names_them()
     {
        let mut busy = serving(
            node("gpu-1", NodeStatus::Online),
            [
                instance("support", InstancePhase::Ready),
                instance("triage", InstancePhase::Ready),
            ],
        );
        busy.facts = Some(NodeFactsResponse {
            cards: Vec::new(),
            agent_version: "0.3.17".into(),
        });

        let row = row(&busy);

        assert_eq!(
            [&row[0], &row[1], &row[2], &row[3]],
            ["gpu-1", "online", "0", "support, triage"]
        );
    }

    #[test]
    fn given_a_node_that_reported_nothing_when_listing_it_then_its_cards_and_programs_are_empty() {
        let silent = node("gpu-1", NodeStatus::Enrolled);

        let row = row(&silent);

        assert_eq!([&row[2], &row[3]], ["", ""]);
    }
}
