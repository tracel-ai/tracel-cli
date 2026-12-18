use std::time::Duration;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use tracel_client::console::metabolic::MetabolicNodeResponse;

use super::waiting::{Goal, Waiter};
use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::context::CliContext;
use crate::ui::{FlowResult, Layout};

/// Wait for a node to enroll and come online
///
/// Passes once the node is online, and fails with `FAILED` when the node is revoked while it
/// waits. A node that hasn't enrolled is waited for at most 15 minutes, the life of its token,
/// or `--timeout` seconds if that is shorter.
#[derive(Args, Debug)]
pub struct WaitForNode {
    /// Node name or id
    #[arg(value_name = "NODE", value_parser = NonEmptyStringValueParser::new())]
    pub node: String,
    /// Stop waiting after this many seconds
    #[arg(long, value_name = "SECONDS", value_parser = clap::value_parser!(u64).range(1..))]
    pub timeout: Option<u64>,
    /// Check the node every this many seconds
    #[arg(long, value_name = "SECONDS", default_value_t = 5, value_parser = clap::value_parser!(u64).range(1..))]
    pub interval: u64,
}

impl Command for WaitForNode {
    const NAME: &'static str = "wait";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str =
        "The node, as `metabolic nodes get` shows it once the wait has ended.";
    type Scope = Project;
    type Output = FlowResult<MetabolicNodeResponse>;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Wait for node '{}'", self.node))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let cluster = ProjectCluster::find(project, context)?;
        let waiter = Waiter::new(
            &cluster,
            Goal::Online,
            Duration::from_secs(self.interval),
            self.timeout.map(Duration::from_secs),
        );
        let node = waiter.wait(&self.node, &self.node, context)?;
        let summary = online_text(&node);
        Ok(FlowResult::new(node, summary))
    }
}

/// What the wait ends on: the node, how many cards it has and the release it runs, as far as
/// it has reported them.
fn online_text(node: &MetabolicNodeResponse) -> String {
    let name = &node.name;
    match &node.facts {
        Some(facts) => {
            let cards = facts.cards.len();
            let noun = if cards == 1 { "card" } else { "cards" };
            format!(
                "{name} is online with {cards} {noun}, on release {}.",
                facts.agent_version
            )
        }
        None => format!("{name} is online."),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::metabolic::{CardResponse, NodeFactsResponse, NodeStatus};

    use super::*;
    use crate::commands::metabolic::sample::node;

    fn with_cards(cards: usize) -> MetabolicNodeResponse {
        let mut online = node("gpu-1", NodeStatus::Online);
        online.facts = Some(NodeFactsResponse {
            agent_version: "v0.3.17".into(),
            cards: (0..cards)
                .map(|_| CardResponse {
                    name: None,
                    memory_capacity_bytes: None,
                    backends: Vec::new(),
                    lent_as: None,
                })
                .collect(),
        });
        online
    }

    #[rstest]
    #[case::one_card(1, "gpu-1 is online with 1 card, on release v0.3.17.")]
    #[case::two_cards(2, "gpu-1 is online with 2 cards, on release v0.3.17.")]
    fn given_a_node_that_reported_its_cards_when_it_is_online_then_the_summary_counts_them_and_names_its_release(
        #[case] cards: usize,
        #[case] expected: &str,
    ) {
        let text = online_text(&with_cards(cards));

        assert_eq!(text, expected);
    }

    #[test]
    fn given_a_node_that_reported_nothing_when_it_is_online_then_the_summary_only_says_so() {
        let silent = node("gpu-1", NodeStatus::Online);

        let text = online_text(&silent);

        assert_eq!(text, "gpu-1 is online.");
    }
}
