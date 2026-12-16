use std::time::Duration;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;
use tracel_client::console::metabolic::MetabolicNodeResponse;

use super::revoked::refuse_revoked;
use super::waiting::{Goal, Wait};
use crate::command::{Command, Confirmation, Effect, Project, Question};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::commands::metabolic::placement::Placed;
use crate::commands::metabolic::wording::stops_text;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::{FlowResult, Layout};

const UPGRADE_VERB: &str = "upgrade it";
const DISRUPTION: &str =
    "It stops taking requests and restarts, after up to 5 minutes for running replies.";

/// Move a node to the newest release of the node program
///
/// The node stops taking requests, waits for the replies it is writing to end, and
/// restarts. It asks first when the node serves anything.
#[derive(Args, Debug)]
#[command(mut_arg("yes", |yes| yes.help("Upgrade without asking")))]
pub struct UpgradeNode {
    /// Node name or id
    #[arg(value_name = "NODE", value_parser = NonEmptyStringValueParser::new())]
    pub node: String,
    /// Wait until the node is back online on the new release
    #[arg(long)]
    pub wait: bool,
    /// With --wait, stop waiting after this many seconds
    #[arg(
        long,
        value_name = "SECONDS",
        requires = "wait",
        value_parser = clap::value_parser!(u64).range(1..)
    )]
    pub timeout: Option<u64>,
    #[command(flatten)]
    pub confirmation: Confirmation,
}

#[derive(Serialize)]
pub struct NodeUpgraded {
    pub id: String,
    pub name: String,
    /// The release the node ran, when it has reported it.
    pub from: Option<String>,
    pub to: String,
    /// Whether the node runs the release already, which is only known with --wait.
    pub done: bool,
}

impl Command for UpgradeNode {
    const NAME: &'static str = "upgrade";
    const EFFECT: Effect = Effect::Disrupt;
    type Scope = Project;
    type Output = FlowResult<NodeUpgraded>;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Upgrade node '{}'", self.node))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let cluster = ProjectCluster::find(project, context)?;
        let nodes = cluster.nodes()?;
        let node = cluster.pick_node(nodes.clone(), &self.node)?;
        refuse_revoked(&node)?;
        let release = newer_release(&node, context)?;
        self.ask(&node, &release, &nodes, context)?;
        cluster.upgrade_node(&node)?;
        let upgraded = NodeUpgraded {
            id: node.id.clone(),
            name: node.name.clone(),
            from: node.facts.as_ref().map(|facts| facts.agent_version.clone()),
            to: release.clone(),
            done: self.wait,
        };
        if !self.wait {
            let get = context.command(&["metabolic", "nodes", "get", &node.name]);
            let summary = format!("Asked {} to upgrade to {release}.", node.name);
            return Ok(FlowResult::new(upgraded, summary).followed_by([get]));
        }
        Wait {
            cluster: &cluster,
            node: &node.id,
            goal: Goal::Release(release.clone()),
            timeout: self.timeout.map(Duration::from_secs),
        }
        .run(context)?;
        let summary = format!("Upgraded {} to {release}.", node.name);
        Ok(FlowResult::new(upgraded, summary))
    }
}

impl UpgradeNode {
    /// Ask whether to upgrade `node` to `release`, when that interrupts what it serves.
    fn ask(
        &self,
        node: &MetabolicNodeResponse,
        release: &str,
        nodes: &[MetabolicNodeResponse],
        context: &CliContext,
    ) -> anyhow::Result<()> {
        let name = &node.name;
        let question = Question {
            text: format!("Upgrade {name} to {release}?"),
            action: format!("Upgrading {name} to {release}"),
            verb: UPGRADE_VERB,
            declined: format!("{name} was not upgraded."),
        };
        let terminal = context.terminal();
        match impact(node, nodes) {
            Impact::Nothing => Ok(()),
            Impact::Replies => {
                let question = Question {
                    text: format!("{} {DISRUPTION}", question.text),
                    ..question
                };
                self.confirmation.clone().ask(terminal, question)
            }
            Impact::Stops(stops) => self
                .confirmation
                .clone()
                .ask_naming(terminal, question, DISRUPTION, &stops),
        }
    }
}

/// What upgrading a node does to what it serves.
#[derive(Debug, PartialEq, Eq)]
enum Impact {
    /// It serves nothing.
    Nothing,
    /// It answers requests that other nodes could answer.
    Replies,
    /// Programs that no other node serves stop serving, as this says.
    Stops(String),
}

fn impact(node: &MetabolicNodeResponse, nodes: &[MetabolicNodeResponse]) -> Impact {
    if !Placed::on(node).any(|placed| placed.serves()) {
        return Impact::Nothing;
    }
    match stops_text(&node.name, &Placed::stopping_with(node, nodes)) {
        Some(stops) => Impact::Stops(stops),
        None => Impact::Replies,
    }
}

/// The release `node` can move to, or why it can't.
fn newer_release(node: &MetabolicNodeResponse, context: &CliContext) -> Result<String, CliError> {
    let name = &node.name;
    if let Some(requested) = &node.upgrade.requested {
        return Err(CliError::new(
            ErrorKind::Conflict,
            format!("{name} is already upgrading to {}.", requested.version),
        )
        .with_hint(format!(
            "See how it goes with `{}`.",
            context.command(&["metabolic", "nodes", "get", name])
        )));
    }
    node.upgrade.available_version.clone().ok_or_else(|| {
        let runs = node
            .facts
            .as_ref()
            .map(|facts| format!(", which runs {}", facts.agent_version))
            .unwrap_or_default();
        CliError::new(
            ErrorKind::Conflict,
            format!("There is no newer release for {name}{runs}."),
        )
    })
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::metabolic::{
        InstancePhase, NodeFactsResponse, NodeStatus, RequestedUpgradeResponse,
    };

    use super::*;
    use crate::commands::metabolic::sample::{instance, node, serving};
    use crate::error::{ErrorReport, classify};
    use crate::test_support::context;

    fn serving_support(name: &str, status: NodeStatus) -> MetabolicNodeResponse {
        serving(
            node(name, status),
            [instance("support", InstancePhase::Ready)],
        )
    }

    #[rstest]
    #[case::nothing_placed(vec![node("gpu-1", NodeStatus::Online)], Impact::Nothing)]
    #[case::still_loading(
        vec![serving(node("gpu-1", NodeStatus::Online), [instance("support", InstancePhase::LoadingWeights)])],
        Impact::Nothing
    )]
    #[case::served_elsewhere_too(
        vec![serving_support("gpu-1", NodeStatus::Online), serving_support("gpu-2", NodeStatus::Online)],
        Impact::Replies
    )]
    #[case::served_only_here(
        vec![serving_support("gpu-1", NodeStatus::Online), node("gpu-2", NodeStatus::Online)],
        Impact::Stops("support runs only on gpu-1, so it stops serving.".into())
    )]
    fn given_a_cluster_when_upgrading_its_first_node_then_it_is_asked_what_it_interrupts(
        #[case] nodes: Vec<MetabolicNodeResponse>,
        #[case] expected: Impact,
    ) {
        let impact = impact(&nodes[0], &nodes);

        assert_eq!(impact, expected);
    }

    #[test]
    fn given_a_node_with_a_newer_release_when_choosing_what_to_upgrade_to_then_it_is_that_release()
    {
        let mut node = node("gpu-1", NodeStatus::Online);
        node.upgrade.available_version = Some("v0.3.18".into());

        let release = newer_release(&node, &context(&[]));

        assert_eq!(release.unwrap(), "v0.3.18");
    }

    #[rstest]
    #[case::on_the_newest(
        Some("v0.3.17"),
        "There is no newer release for gpu-1, which runs v0.3.17."
    )]
    #[case::not_reported(None, "There is no newer release for gpu-1.")]
    fn given_a_node_with_no_newer_release_when_choosing_what_to_upgrade_to_then_it_conflicts_naming_the_release_it_runs(
        #[case] runs: Option<&str>,
        #[case] expected: &str,
    ) {
        let mut node = node("gpu-1", NodeStatus::Online);
        node.facts = runs.map(|agent_version| NodeFactsResponse {
            cards: Vec::new(),
            agent_version: agent_version.into(),
        });

        let error = newer_release(&node, &context(&[])).unwrap_err();

        assert_eq!(error.kind, ErrorKind::Conflict);
        assert_eq!(error.to_string(), expected);
    }

    #[test]
    fn given_a_node_that_is_upgrading_when_choosing_what_to_upgrade_to_then_it_conflicts_and_the_hint_follows_it()
     {
        let mut upgrading = node("gpu-1", NodeStatus::Online);
        upgrading.upgrade.available_version = Some("v0.3.18".into());
        upgrading.upgrade.requested = Some(RequestedUpgradeResponse {
            version: "v0.3.18".into(),
            requested_at: "2026-12-16T09:00:00Z".into(),
            phase: None,
        });
        let context = context(&["--project", "acme/chat"]);

        let error = newer_release(&upgrading, &context).unwrap_err();

        let error = anyhow::Error::new(error);
        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::Conflict);
        assert!(report.message.contains("v0.3.18"), "{}", report.message);
        assert!(
            report
                .hint
                .unwrap()
                .contains("tracel metabolic nodes get gpu-1 --project acme/chat")
        );
    }
}
