use std::io::{self, Write};

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;
use tracel_client::console::metabolic::{
    CardResponse, FailedUpgradeResponse, LendingPhase, MetabolicNodeResponse, NodeLendingResponse,
};

use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::commands::metabolic::placement::{NodeNames, Placed};
use crate::commands::metabolic::wording::{last_seen_text, load_text, phase_name, yes_no};
use crate::context::CliContext;
use crate::ui::{Details, Human, Render, Table, size, when};

/// Show a node with its cards and the programs placed on them
#[derive(Args, Debug)]
pub struct GetNode {
    /// Node name or id
    #[arg(value_parser = NonEmptyStringValueParser::new())]
    pub node: String,
}

/// A node, with the names of the others to say whose cards it borrows.
#[derive(Serialize)]
#[serde(transparent)]
pub struct NodeDetails {
    pub node: MetabolicNodeResponse,
    #[serde(skip)]
    pub names: NodeNames,
}

impl Command for GetNode {
    const NAME: &'static str = "get";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = "The node, with its `id`, `name`, `status`, `last_seen_at`, `facts`, `groups`, `upgrade` and `lending`.";
    type Scope = Project;
    type Output = NodeDetails;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<NodeDetails> {
        let cluster = ProjectCluster::find(project, context)?;
        let nodes = cluster.nodes()?;
        let names = NodeNames::of(&nodes);
        let node = cluster.pick_node(nodes, &self.node)?;
        Ok(NodeDetails { node, names })
    }
}

impl Render for NodeDetails {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        identity(&self.node).write(out)?;
        writeln!(out)?;
        out.heading("Cards")?;
        cards(&self.node).write(out)?;
        writeln!(out)?;
        out.heading("Programs")?;
        programs(self).write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(format!("{} is {}.", self.node.name, self.node.status))
    }
}

fn identity(node: &MetabolicNodeResponse) -> Details {
    Details::new()
        .field("Name", &node.name)
        .field("ID", &node.id)
        .field("Status", &node.status)
        .field("Last seen", last_seen_text(node))
        .optional(
            "Upgrade",
            node.upgrade.last_failure.as_ref().map(upgrade_text),
        )
        .optional("Lending", node.lending.as_ref().map(lending_text))
}

fn cards(node: &MetabolicNodeResponse) -> Table<4> {
    let cards = node.facts.as_ref().map_or(&[][..], |facts| &facts.cards);
    Table::new(["CARD", "NAME", "MEMORY", "LENT"])
        .empty("Not reported yet.")
        .rows(cards.iter().map(|card| {
            [
                card_label(card),
                card.name.clone().unwrap_or_default(),
                card.memory_capacity_bytes.map(size).unwrap_or_default(),
                yes_no(is_lent(card, node.lending.as_ref())).into(),
            ]
        }))
}

fn programs(details: &NodeDetails) -> Table<4> {
    Table::new(["PROGRAM", "PHASE", "CARDS", "LAST LOAD"])
        .empty("None placed.")
        .rows(Placed::on(&details.node).map(|placed| {
            [
                placed.instance.name.clone(),
                phase_name(placed.instance.phase.as_ref()),
                details.names.cards(placed.group).join(", "),
                load_text(placed.instance.last_load.as_ref()),
            ]
        }))
}

/// The label a card is used by: its default backend's, else its first.
fn card_label(card: &CardResponse) -> String {
    card.backends
        .iter()
        .find(|backend| backend.default)
        .or(card.backends.first())
        .map(|backend| backend.label.clone())
        .unwrap_or_default()
}

/// Whether `card` is lent to another node: asked for, and the node lends.
fn is_lent(card: &CardResponse, lending: Option<&NodeLendingResponse>) -> bool {
    let (Some(label), Some(lending)) = (&card.lent_as, lending) else {
        return false;
    };
    lending.phase == LendingPhase::Lent && lending.devices.contains(label)
}

fn upgrade_text(failure: &FailedUpgradeResponse) -> String {
    format!(
        "to {} failed at {}: {}",
        failure.version,
        when(&failure.failed_at),
        failure.message
    )
}

fn lending_text(lending: &NodeLendingResponse) -> String {
    let devices = lending.devices.join(", ");
    match (&lending.phase, &lending.refusal_reason) {
        (LendingPhase::Refused, Some(reason)) => format!("refused {devices}: {reason}"),
        (phase, _) => format!("{phase} {devices}"),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::metabolic::CardBackendResponse;

    use super::*;

    fn card(lent_as: Option<&str>) -> CardResponse {
        CardResponse {
            name: None,
            memory_capacity_bytes: None,
            backends: vec![CardBackendResponse {
                label: "cuda:0".into(),
                default: true,
            }],
            lent_as: lent_as.map(String::from),
        }
    }

    fn lending(phase: LendingPhase, refusal_reason: Option<&str>) -> NodeLendingResponse {
        NodeLendingResponse {
            devices: vec!["gpu-1:cuda:0".into()],
            phase,
            refusal_reason: refusal_reason.map(String::from),
        }
    }

    #[rstest]
    #[case::lent(Some("gpu-1:cuda:0"), Some(LendingPhase::Lent), true)]
    #[case::not_lending_yet(Some("gpu-1:cuda:0"), Some(LendingPhase::Waiting), false)]
    #[case::another_card_asked_for(Some("gpu-1:cuda:1"), Some(LendingPhase::Lent), false)]
    #[case::nothing_asked_for(Some("gpu-1:cuda:0"), None, false)]
    #[case::never_lendable(None, Some(LendingPhase::Lent), false)]
    fn given_a_card_and_the_node_lending_when_asking_whether_it_is_lent_then_only_an_asked_card_of_a_lending_node_is(
        #[case] lent_as: Option<&str>,
        #[case] phase: Option<LendingPhase>,
        #[case] expected: bool,
    ) {
        let lending = phase.map(|phase| lending(phase, None));

        let lent = is_lent(&card(lent_as), lending.as_ref());

        assert_eq!(lent, expected);
    }

    #[rstest]
    #[case::default_backend(&[("cuda:0", false), ("wgpu:0", true)], "wgpu:0")]
    #[case::first_backend(&[("cuda:0", false), ("wgpu:0", false)], "cuda:0")]
    #[case::no_backend(&[], "")]
    fn given_the_backends_of_a_card_when_labelling_it_then_the_default_comes_before_the_first(
        #[case] backends: &[(&str, bool)],
        #[case] expected: &str,
    ) {
        let mut card = card(None);
        card.backends = backends
            .iter()
            .map(|(label, default)| CardBackendResponse {
                label: (*label).into(),
                default: *default,
            })
            .collect();

        let label = card_label(&card);

        assert_eq!(label, expected);
    }

    #[rstest]
    #[case::refused_with_a_reason(
        lending(LendingPhase::Refused, Some("The card is in use.")),
        "refused gpu-1:cuda:0: The card is in use."
    )]
    #[case::refused_without_a_reason(lending(LendingPhase::Refused, None), "refused gpu-1:cuda:0")]
    #[case::lent(lending(LendingPhase::Lent, None), "lent gpu-1:cuda:0")]
    fn given_the_lending_of_a_node_when_describing_it_then_it_says_the_phase_and_the_cards(
        #[case] lending: NodeLendingResponse,
        #[case] expected: &str,
    ) {
        let text = lending_text(&lending);

        assert_eq!(text, expected);
    }
}
