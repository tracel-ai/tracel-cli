use std::io::{self, Write};

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;
use tracel_client::console::metabolic::{
    CardResponse, LendingPhase, MetabolicNodeResponse, NodeLendingResponse,
};

use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::{find_cluster, node, pick};
use crate::commands::metabolic::placement::{NodeNames, load_text, phase_name, placed_on};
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
    node: MetabolicNodeResponse,
    #[serde(skip)]
    names: NodeNames,
}

impl Command for GetNode {
    const NAME: &'static str = "get";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = NodeDetails;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<NodeDetails> {
        let console = project.connect(context)?;
        let cluster = find_cluster(&console, context)?;
        let nodes = console.ask(|_, _| cluster.nodes())?;
        let names = NodeNames::of(&nodes);
        let found = pick(nodes, &self.node, |node| &node.id, |node| &node.name)
            .ok_or_else(|| node(&self.node).missing_from(console.project(), context))?;
        Ok(NodeDetails { node: found, names })
    }
}

impl Render for NodeDetails {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        let node = &self.node;
        let failure = node.upgrade.last_failure.as_ref().map(|failure| {
            format!(
                "to {} failed at {}: {}",
                failure.version,
                when(&failure.failed_at),
                failure.message
            )
        });
        let mut details = Details::new()
            .field("Name", &node.name)
            .field("ID", &node.id)
            .field("Status", &node.status)
            .field(
                "Last seen",
                node.last_seen_at
                    .as_deref()
                    .map_or_else(|| "-".into(), when),
            );
        if let Some(failure) = failure {
            details = details.field("Upgrade", failure);
        }
        if let Some(lending) = &node.lending {
            details = details.field("Lending", lending_text(lending));
        }
        details.write(out)?;

        writeln!(out)?;
        out.heading("Cards")?;
        let cards = node.facts.as_ref().map_or(&[][..], |facts| &facts.cards);
        Table::new(["CARD", "NAME", "MEMORY", "LENT"])
            .empty("Not reported yet.")
            .rows(cards.iter().map(|card| {
                [
                    card_label(card),
                    card.name.clone().unwrap_or_else(|| "-".into()),
                    card.memory_capacity_bytes.map_or_else(|| "-".into(), size),
                    if is_lent(card, node.lending.as_ref()) {
                        "yes".into()
                    } else {
                        "-".into()
                    },
                ]
            }))
            .write(out)?;

        writeln!(out)?;
        out.heading("Programs")?;
        Table::new(["PROGRAM", "PHASE", "CARDS", "LAST LOAD"])
            .empty("None placed.")
            .rows(placed_on(node).map(|placed| {
                [
                    placed.instance.name.clone(),
                    phase_name(placed.instance.phase.as_ref()),
                    self.names.cards(placed.group).join(", "),
                    load_text(placed.instance.last_load.as_ref()),
                ]
            }))
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(format!("{} is {}.", self.node.name, self.node.status))
    }
}

/// The label a card is used by: its default backend's, else its first.
fn card_label(card: &CardResponse) -> String {
    card.backends
        .iter()
        .find(|backend| backend.default)
        .or(card.backends.first())
        .map_or_else(|| "-".into(), |backend| backend.label.clone())
}

/// Whether `card` is lent to another node: asked for, and the node lends.
fn is_lent(card: &CardResponse, lending: Option<&NodeLendingResponse>) -> bool {
    let (Some(label), Some(lending)) = (&card.lent_as, lending) else {
        return false;
    };
    lending.phase == LendingPhase::Lent && lending.devices.contains(label)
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

    fn lending(phase: LendingPhase) -> NodeLendingResponse {
        NodeLendingResponse {
            devices: vec!["gpu-1:cuda:0".into()],
            phase,
            refusal_reason: None,
        }
    }

    #[rstest]
    #[case::lent(Some("gpu-1:cuda:0"), Some(LendingPhase::Lent), true)]
    #[case::still_waiting(Some("gpu-1:cuda:0"), Some(LendingPhase::Waiting), false)]
    #[case::refused(Some("gpu-1:cuda:0"), Some(LendingPhase::Refused), false)]
    #[case::another_card_asked_for(Some("gpu-1:cuda:1"), Some(LendingPhase::Lent), false)]
    #[case::nothing_asked_for(Some("gpu-1:cuda:0"), None, false)]
    #[case::never_lendable(None, Some(LendingPhase::Lent), false)]
    fn given_a_card_and_the_node_lending_when_asking_whether_it_is_lent_then_only_an_asked_card_of_a_lending_node_is(
        #[case] lent_as: Option<&str>,
        #[case] phase: Option<LendingPhase>,
        #[case] expected: bool,
    ) {
        let lending = phase.map(lending);

        let lent = is_lent(&card(lent_as), lending.as_ref());

        assert_eq!(lent, expected);
    }
}
