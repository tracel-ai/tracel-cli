use std::time::Duration;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;
use tracel_client::console::metabolic::MetabolicNodeResponse;

use super::get::GetNode;
use super::waiting::{Goal, Waiter};
use crate::command::{Command, Confirmation, Effect, Project, Question};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::commands::metabolic::impact::Impact;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind, classify};
use crate::ui::{FlowResult, Layout};

const UPGRADE_VERB: &str = "upgrade it";
const DISRUPTION: &str = "It stops taking requests, gives replies in progress up to 5 minutes to \
                          finish, then restarts.";

/// Upgrade a node to the latest release
///
/// The node stops taking requests, gives replies in progress up to 5 minutes to finish, and
/// restarts. It asks first only when the node serves anything. A node that was revoked, that is
/// upgrading already, or that runs the latest release fails with `CONFLICT` before anything is
/// asked.
///
/// With `--wait`, it waits until the node is online on the new release, and fails with `FAILED`
/// when the node is revoked while it waits or its upgrade fails. When the Tracel Console can't be
/// reached for long enough, the `UNAVAILABLE` error adds that the upgrade was asked for.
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
    /// With --wait, check the node every this many seconds
    #[arg(
        long,
        value_name = "SECONDS",
        default_value_t = 5,
        requires = "wait",
        value_parser = clap::value_parser!(u64).range(1..)
    )]
    pub interval: u64,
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
    const RETURNS: &'static str = "The node's `id` and `name`, the release it ran `from` when it had reported one, the release it goes `to`, and whether the upgrade is `done`, which is true with `--wait` once the node runs the release.";
    type Scope = Project;
    type Output = FlowResult<NodeUpgraded>;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Upgrade node '{}'", self.node))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let cluster = ProjectCluster::find(project, context)?;
        let nodes = cluster.nodes()?;
        let node = cluster.pick_changeable(nodes.clone(), &self.node)?;
        let offered = newer_release(&node, context)?;
        self.ask(&node, &offered, &nodes, context)?;
        let after = cluster.upgrade_node(&node)?;
        let release = requested_release(&after, &node.id).unwrap_or(offered);
        let upgraded = NodeUpgraded {
            id: node.id.clone(),
            name: node.name.clone(),
            from: node.facts.as_ref().map(|facts| facts.agent_version.clone()),
            to: release.clone(),
            done: self.wait,
        };
        if !self.wait {
            let get = context.command::<GetNode>(&[&node.name]);
            let summary = format!("Asked {} to upgrade to {release}.", node.name);
            return Ok(FlowResult::new(upgraded, summary).followed_by([get]));
        }
        let waiter = Waiter::new(
            &cluster,
            Goal::Release(release.clone()),
            Duration::from_secs(self.interval),
            self.timeout.map(Duration::from_secs),
        );
        waiter
            .wait(&node.id, &node.name, context)
            .map_err(|error| explain_lost_wait(error, &node.name, &release))?;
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
        let impact = Impact::of(node, nodes);
        if !impact.disrupts() {
            return Ok(());
        }
        let question = Question {
            text: format!("Upgrade {name} to {release}?"),
            action: format!("Upgrading {name} to {release}"),
            verb: UPGRADE_VERB,
            declined: format!("{name} was not upgraded."),
        };
        self.confirmation.clone().ask_naming(
            context.terminal(),
            question,
            DISRUPTION,
            impact.stops(),
        )
    }
}

/// The release the Tracel Console asked the node `id` to move to, as `nodes` tell it. It is the
/// newest one at the time of the request, which may be newer than the one offered before.
fn requested_release(nodes: &[MetabolicNodeResponse], id: &str) -> Option<String> {
    let node = nodes.iter().find(|node| node.id == id)?;
    let requested = node.upgrade.requested.as_ref()?;
    Some(requested.version.clone())
}

/// Say that the upgrade was asked for, when the wait for it lost the Tracel Console.
fn explain_lost_wait(error: anyhow::Error, node: &str, release: &str) -> anyhow::Error {
    match classify(&error) {
        ErrorKind::Unavailable => error.context(format!(
            "Asked {node} to upgrade to {release}, but couldn't follow it"
        )),
        _ => error,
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
            context.command::<GetNode>(&[name])
        )));
    }
    node.upgrade.available_version.clone().ok_or_else(|| {
        let message = match &node.facts {
            Some(facts) => format!(
                "{name} already runs the latest release ({}).",
                facts.agent_version
            ),
            None => format!("There is no newer release for {name}."),
        };
        CliError::new(ErrorKind::Conflict, message)
    })
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::metabolic::{
        NodeFactsResponse, NodeStatus, RequestedUpgradeResponse,
    };

    use super::*;
    use crate::commands::metabolic::sample::{node, serving_support};
    use crate::error::{ErrorReport, classify};
    use crate::test_support::{arguments, context};

    #[test]
    fn given_a_node_with_a_newer_release_when_choosing_what_to_upgrade_to_then_it_is_that_release()
    {
        let mut node = node("gpu-1", NodeStatus::Online);
        node.upgrade.available_version = Some("v0.3.18".into());

        let release = newer_release(&node, &context(&[]));

        assert_eq!(release.unwrap(), "v0.3.18");
    }

    #[rstest]
    #[case::on_the_newest(Some("v0.3.17"), "gpu-1 already runs the latest release (v0.3.17).")]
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

    fn upgrading_gpu_1() -> UpgradeNode {
        arguments(&["gpu-1"])
    }

    #[test]
    fn given_a_node_that_serves_nothing_when_asking_to_upgrade_it_then_nothing_is_asked() {
        let nodes = [node("gpu-1", NodeStatus::Online)];

        let asked = upgrading_gpu_1().ask(&nodes[0], "v0.3.18", &nodes, &context(&[]));

        assert!(asked.is_ok());
    }

    #[rstest]
    #[case::served_elsewhere_too(&["gpu-1", "gpu-2"], "")]
    #[case::served_only_here(&["gpu-1"], " support runs only on gpu-1, so it will stop serving.")]
    fn given_a_node_that_serves_when_asking_to_upgrade_it_with_no_one_to_answer_then_the_error_says_what_it_interrupts(
        #[case] serving_nodes: &[&str],
        #[case] stops: &str,
    ) {
        let nodes: Vec<MetabolicNodeResponse> = serving_nodes
            .iter()
            .map(|name| serving_support(name, NodeStatus::Online))
            .collect();

        let error = upgrading_gpu_1()
            .ask(&nodes[0], "v0.3.18", &nodes, &context(&[]))
            .unwrap_err();

        assert_eq!(
            ErrorReport::new(&error).message,
            format!("Upgrading gpu-1 to v0.3.18 needs confirmation. {DISRUPTION}{stops}")
        );
    }

    #[rstest]
    #[case::a_newer_one_than_offered("id-of-gpu-1", Some("v0.3.19"))]
    #[case::a_node_that_is_not_listed("id-of-gpu-9", None)]
    fn given_the_nodes_after_the_request_when_reading_the_release_asked_for_then_it_is_the_console_s(
        #[case] id: &str,
        #[case] expected: Option<&str>,
    ) {
        let mut asked = node("gpu-1", NodeStatus::Online);
        asked.upgrade.requested = Some(RequestedUpgradeResponse {
            version: "v0.3.19".into(),
            requested_at: "2026-12-16T09:00:00Z".into(),
            phase: None,
        });

        let release = requested_release(&[asked], id);

        assert_eq!(release.as_deref(), expected);
    }
}
