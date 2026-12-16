use std::thread;
use std::time::Duration;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;
use tracel_client::console::metabolic::{MetabolicNodeResponse, NodeStatus};

use super::revoked::refuse_revoked;
use crate::command::{Command, Confirmation, Effect, Project, Question};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::commands::metabolic::placement::Placed;
use crate::commands::metabolic::wording::stops_text;
use crate::context::CliContext;
use crate::ui::{FlowResult, Layout, duration};

const REVOKE_VERB: &str = "revoke it";
const WARNING: &str = "It can never reconnect.";
const DEFAULT_GRACE_SECONDS: u64 = 30;

/// Revoke a node, so that it can never reconnect
///
/// Revoking closes the node's tunnel at once, which cuts the replies it is writing. So the
/// programs placed on the node are unloaded first, and running replies get --grace seconds
/// to end. --now skips both.
#[derive(Args, Debug)]
#[command(mut_arg("yes", |yes| yes.help("Revoke without asking")))]
pub struct RevokeNode {
    /// Node name or id
    #[arg(value_name = "NODE", value_parser = NonEmptyStringValueParser::new())]
    pub node: String,
    /// Seconds to give running replies to end, once the programs are unloaded
    #[arg(
        long,
        value_name = "SECONDS",
        default_value_t = DEFAULT_GRACE_SECONDS,
        conflicts_with = "now"
    )]
    pub grace: u64,
    /// Revoke at once, without unloading the programs or waiting for replies
    #[arg(long)]
    pub now: bool,
    #[command(flatten)]
    pub confirmation: Confirmation,
}

#[derive(Serialize)]
pub struct NodeRevoked {
    pub id: String,
    pub name: String,
    pub revoked: bool,
    /// The programs that were unloaded from the node first.
    pub unloaded: Vec<String>,
    /// How long running replies were given to end.
    pub grace_seconds: u64,
}

impl Command for RevokeNode {
    const NAME: &'static str = "revoke";
    const EFFECT: Effect = Effect::Destroy;
    type Scope = Project;
    type Output = FlowResult<NodeRevoked>;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Revoke node '{}'", self.node))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let terminal = context.terminal();
        let cluster = ProjectCluster::find(project, context)?;
        let nodes = cluster.nodes()?;
        let node = cluster.pick_node(nodes.clone(), &self.node)?;
        refuse_revoked(&node)?;
        let question = question(&node.name);
        match stops_text(&node.name, &Placed::stopping_with(&node, &nodes)) {
            Some(stops) => self
                .confirmation
                .ask_naming(terminal, question, WARNING, &stops)?,
            None => {
                let question = Question {
                    text: format!("{} {WARNING}", question.text),
                    ..question
                };
                self.confirmation.ask(terminal, question)?
            }
        }
        let first = before_revoking(&node, self.now, self.grace);
        if !first.unload.is_empty() {
            cluster.unload_node(&node)?;
            terminal.step(&format!(
                "Unloaded {} from {}.",
                first.unload.join(", "),
                node.name
            ));
            let given = duration(first.grace);
            let spinner = terminal.spinner(format!("Giving running replies {given} to end"));
            thread::sleep(first.grace);
            spinner.clear();
            terminal.step(&format!("Gave running replies {given} to end."));
        }
        cluster.revoke_node(&node)?;
        let summary = format!("Revoked {}.", node.name);
        let revoked = NodeRevoked {
            id: node.id,
            name: node.name,
            revoked: true,
            unloaded: first.unload,
            grace_seconds: first.grace.as_secs(),
        };
        Ok(FlowResult::new(revoked, summary))
    }
}

fn question(name: &str) -> Question {
    Question {
        text: format!("Revoke {name}?"),
        action: format!("Revoking {name}"),
        verb: REVOKE_VERB,
        declined: format!("{name} was not revoked."),
    }
}

/// What is done to a node before it is revoked.
#[derive(Debug, PartialEq, Eq)]
struct Winding {
    /// The programs to unload, each once.
    unload: Vec<String>,
    /// How long running replies are given to end, once they are unloaded.
    grace: Duration,
}

/// What to do before revoking `node`: unload what it holds and give running replies `grace`
/// seconds, unless `now` skips that, or the node is not connected and has no replies running.
fn before_revoking(node: &MetabolicNodeResponse, now: bool, grace: u64) -> Winding {
    let connected = matches!(node.status, NodeStatus::Online | NodeStatus::Draining);
    let mut unload: Vec<String> = Vec::new();
    for placed in Placed::on(node) {
        if !unload.contains(&placed.instance.name) {
            unload.push(placed.instance.name.clone());
        }
    }
    match connected && !now && !unload.is_empty() {
        true => Winding {
            unload,
            grace: Duration::from_secs(grace),
        },
        false => Winding {
            unload: Vec::new(),
            grace: Duration::ZERO,
        },
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::metabolic::InstancePhase;

    use super::*;
    use crate::commands::metabolic::sample::{instance, node, serving};

    fn holding(status: NodeStatus) -> MetabolicNodeResponse {
        serving(
            node("gpu-1", status),
            [
                instance("support", InstancePhase::Ready),
                instance("triage", InstancePhase::LoadingWeights),
            ],
        )
    }

    #[rstest]
    #[case::online(NodeStatus::Online, false, &["support", "triage"], 30)]
    #[case::draining(NodeStatus::Draining, false, &["support", "triage"], 30)]
    #[case::online_revoked_at_once(NodeStatus::Online, true, &[], 0)]
    #[case::offline(NodeStatus::Offline, false, &[], 0)]
    #[case::not_connected_yet(NodeStatus::Enrolled, false, &[], 0)]
    fn given_a_node_that_holds_programs_when_planning_its_revocation_then_only_a_connected_one_is_unloaded_and_not_with_now(
        #[case] status: NodeStatus,
        #[case] now: bool,
        #[case] unload: &[&str],
        #[case] grace_seconds: u64,
    ) {
        let winding = before_revoking(&holding(status), now, 30);

        assert_eq!(winding.unload, unload);
        assert_eq!(winding.grace, Duration::from_secs(grace_seconds));
    }

    #[test]
    fn given_a_node_that_holds_a_program_on_several_groups_when_planning_its_revocation_then_it_is_unloaded_once()
     {
        let mut node = holding(NodeStatus::Online);
        node.groups.push(node.groups[0].clone());

        let winding = before_revoking(&node, false, 30);

        assert_eq!(winding.unload, ["support", "triage"]);
    }

    #[test]
    fn given_a_connected_node_that_holds_nothing_when_planning_its_revocation_then_no_replies_are_waited_for()
     {
        let empty = node("gpu-1", NodeStatus::Online);

        let winding = before_revoking(&empty, false, 30);

        assert_eq!(winding.grace, Duration::ZERO);
    }

    #[test]
    fn given_a_longer_grace_when_planning_the_revocation_of_a_connected_node_then_replies_get_that_long()
     {
        let winding = before_revoking(&holding(NodeStatus::Online), false, 120);

        assert_eq!(winding.grace, Duration::from_secs(120));
    }
}
