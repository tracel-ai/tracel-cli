use std::thread;
use std::time::{Duration, Instant};

use tracel_client::console::metabolic::{MetabolicNodeResponse, NodeStatus, UpgradePhase};

use crate::commands::metabolic::cluster::{ProjectCluster, find_node};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::{Progress, duration};

const POLL: Duration = Duration::from_secs(5);

/// How long the token that enrolls a node works. The Tracel Console can't list the tokens that
/// are still waiting, so it can't say when one has expired.
const TOKEN_LIFE: Duration = Duration::from_secs(15 * 60);

/// What a wait is for.
#[derive(Debug)]
pub enum Goal {
    /// The node is connected.
    Online,
    /// The node is connected and runs `release`, with no upgrade under way.
    Release(String),
}

/// How a wait stands, as the node was last read.
#[derive(Debug, PartialEq, Eq)]
pub enum Standing {
    Reached,
    /// The node can't reach the goal, for this reason.
    Lost(String),
    /// The goal is not reached yet, and this is where the node is.
    UnderWay(String),
}

impl Goal {
    pub fn judge(&self, node: &MetabolicNodeResponse) -> Standing {
        let name = &node.name;
        if node.status == NodeStatus::Revoked {
            return Standing::Lost(format!("{name} was revoked."));
        }
        match self {
            Self::Online => match node.status {
                NodeStatus::Online => Standing::Reached,
                _ => Standing::UnderWay(format!("{name} is {}", node.status)),
            },
            Self::Release(release) => judge_release(node, release),
        }
    }
}

fn judge_release(node: &MetabolicNodeResponse, release: &str) -> Standing {
    let name = &node.name;
    let version = node
        .facts
        .as_ref()
        .map(|facts| facts.agent_version.as_str());
    let upgrading = node.upgrade.requested.as_ref();
    if upgrading.is_none() {
        if let Some(failure) = node
            .upgrade
            .last_failure
            .as_ref()
            .filter(|failure| same_release(&failure.version, release))
        {
            return Standing::Lost(format!(
                "{name} failed to upgrade to {release}: {}",
                failure.message
            ));
        }
        if node.status == NodeStatus::Online
            && version.is_some_and(|version| same_release(version, release))
        {
            return Standing::Reached;
        }
    }
    Standing::UnderWay(match upgrading.map(|upgrade| upgrade.phase.as_ref()) {
        Some(Some(UpgradePhase::Downloading)) => format!("{name} is downloading {release}"),
        Some(Some(UpgradePhase::Restarting)) => format!("{name} is restarting on {release}"),
        Some(_) => format!("{name} will upgrade to {release} when its running replies end"),
        None => format!("{name} is {}", node.status),
    })
}

/// Whether the releases `a` and `b` are the same one, written with or without the leading `v`.
fn same_release(a: &str, b: &str) -> bool {
    a.trim_start_matches('v') == b.trim_start_matches('v')
}

/// How long to wait, at most: the `timeout`, and for a node that hasn't enrolled no longer
/// than the token that would enroll it works.
pub fn patience(timeout: Option<Duration>, enrolled: bool) -> Option<Duration> {
    match (enrolled, timeout) {
        (true, timeout) => timeout,
        (false, Some(timeout)) => Some(timeout.min(TOKEN_LIFE)),
        (false, None) => Some(TOKEN_LIFE),
    }
}

/// Waiting for the node `node` of a cluster to reach `goal`.
pub struct Wait<'a> {
    pub cluster: &'a ProjectCluster<'a>,
    pub node: &'a str,
    pub goal: Goal,
    pub timeout: Option<Duration>,
}

impl Wait<'_> {
    /// Read the node until it reaches the goal, and return it as last read. It fails when the
    /// goal is lost, and when the time to wait is spent.
    pub fn run(&self, context: &CliContext) -> anyhow::Result<MetabolicNodeResponse> {
        let spinner = context
            .terminal()
            .spinner(format!("Waiting for {}", self.node));
        let waited = self.poll(&spinner, context);
        spinner.clear();
        waited
    }

    fn poll(
        &self,
        spinner: &Progress,
        context: &CliContext,
    ) -> anyhow::Result<MetabolicNodeResponse> {
        let started = Instant::now();
        loop {
            let (standing, enrolled) = match find_node(self.cluster.nodes()?, self.node) {
                None => (format!("{} hasn't enrolled", self.node), false),
                Some(node) => match self.goal.judge(&node) {
                    Standing::Reached => return Ok(node),
                    Standing::Lost(reason) => {
                        return Err(CliError::new(ErrorKind::JobFailed, reason).into());
                    }
                    Standing::UnderWay(standing) => (standing, true),
                },
            };
            spinner.set_message(&standing);
            let left = patience(self.timeout, enrolled)
                .map(|patience| patience.saturating_sub(started.elapsed()));
            if left.is_some_and(|left| left.is_zero()) {
                let waited = duration(started.elapsed());
                return Err(timed_out(
                    &standing, &waited, enrolled, self.node, &self.goal, context,
                )
                .into());
            }
            thread::sleep(left.map_or(POLL, |left| POLL.min(left)));
        }
    }
}

/// The error for a wait that is spent while the node is `standing`, after `waited`.
fn timed_out(
    standing: &str,
    waited: &str,
    enrolled: bool,
    node: &str,
    goal: &Goal,
    context: &CliContext,
) -> CliError {
    let hint = match (enrolled, goal) {
        (false, _) => format!(
            "The Tracel Console can't say whether its token has expired. If it has, run `{}` \
             for a new one.",
            context.command(&["metabolic", "nodes", "add", node])
        ),
        (true, Goal::Online) => format!(
            "Wait for it again with `{}`.",
            context.command(&["metabolic", "nodes", "wait", node])
        ),
        (true, Goal::Release(_)) => format!(
            "See how it goes with `{}`.",
            context.command(&["metabolic", "nodes", "get", node])
        ),
    };
    CliError::new(ErrorKind::Timeout, format!("{standing} after {waited}.")).with_hint(hint)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::metabolic::{
        FailedUpgradeResponse, NodeFactsResponse, RequestedUpgradeResponse,
    };

    use super::*;
    use crate::commands::metabolic::sample::node;
    use crate::error::{ErrorReport, classify};
    use crate::test_support::context;

    fn on_release(mut node: MetabolicNodeResponse, release: &str) -> MetabolicNodeResponse {
        node.facts = Some(NodeFactsResponse {
            cards: Vec::new(),
            agent_version: release.into(),
        });
        node
    }

    fn upgrading(
        mut node: MetabolicNodeResponse,
        phase: Option<UpgradePhase>,
    ) -> MetabolicNodeResponse {
        node.upgrade.requested = Some(RequestedUpgradeResponse {
            version: "v0.3.18".into(),
            requested_at: "2026-12-16T09:00:00Z".into(),
            phase,
        });
        node
    }

    fn failed(mut node: MetabolicNodeResponse, release: &str) -> MetabolicNodeResponse {
        node.upgrade.last_failure = Some(FailedUpgradeResponse {
            version: release.into(),
            code: "DOWNLOAD".into(),
            message: "Checksum mismatch".into(),
            failed_at: "2026-12-16T09:00:00Z".into(),
        });
        node
    }

    #[rstest]
    #[case::online(NodeStatus::Online, Standing::Reached)]
    #[case::not_connected_yet(NodeStatus::Enrolled, Standing::UnderWay("gpu-1 is enrolled".into()))]
    #[case::offline(NodeStatus::Offline, Standing::UnderWay("gpu-1 is offline".into()))]
    #[case::revoked(NodeStatus::Revoked, Standing::Lost("gpu-1 was revoked.".into()))]
    fn given_a_node_when_waiting_for_it_to_be_online_then_only_a_connected_one_is_reached_and_a_revoked_one_is_lost(
        #[case] status: NodeStatus,
        #[case] expected: Standing,
    ) {
        let standing = Goal::Online.judge(&node("gpu-1", status));

        assert_eq!(standing, expected);
    }

    #[rstest]
    #[case::on_the_release(NodeStatus::Online, "v0.3.18", None, Standing::Reached)]
    #[case::on_the_release_written_without_its_v(
        NodeStatus::Online,
        "0.3.18",
        None,
        Standing::Reached
    )]
    #[case::on_the_old_release(
        NodeStatus::Online,
        "v0.3.17",
        None,
        Standing::UnderWay("gpu-1 is online".into())
    )]
    #[case::offline_on_the_release(
        NodeStatus::Offline,
        "v0.3.18",
        None,
        Standing::UnderWay("gpu-1 is offline".into())
    )]
    #[case::downloading(
        NodeStatus::Online,
        "v0.3.17",
        Some(Some(UpgradePhase::Downloading)),
        Standing::UnderWay("gpu-1 is downloading v0.3.18".into())
    )]
    #[case::restarting(
        NodeStatus::Online,
        "v0.3.17",
        Some(Some(UpgradePhase::Restarting)),
        Standing::UnderWay("gpu-1 is restarting on v0.3.18".into())
    )]
    #[case::waiting_for_replies_to_end(
        NodeStatus::Online,
        "v0.3.17",
        Some(None),
        Standing::UnderWay("gpu-1 will upgrade to v0.3.18 when its running replies end".into())
    )]
    #[case::still_requested_on_the_release(
        NodeStatus::Online,
        "v0.3.18",
        Some(None),
        Standing::UnderWay("gpu-1 will upgrade to v0.3.18 when its running replies end".into())
    )]
    fn given_a_node_when_waiting_for_it_to_run_a_release_then_it_is_reached_once_it_is_online_on_it_with_no_upgrade_under_way(
        #[case] status: NodeStatus,
        #[case] version: &str,
        #[case] requested: Option<Option<UpgradePhase>>,
        #[case] expected: Standing,
    ) {
        let node = on_release(node("gpu-1", status), version);
        let node = match requested {
            Some(phase) => upgrading(node, phase),
            None => node,
        };

        let standing = Goal::Release("v0.3.18".into()).judge(&node);

        assert_eq!(standing, expected);
    }

    #[rstest]
    #[case::for_that_release("v0.3.18", true)]
    #[case::for_another_release("v0.3.16", false)]
    fn given_an_upgrade_that_failed_when_waiting_for_a_release_then_it_is_lost_only_when_it_was_for_that_release(
        #[case] failed_release: &str,
        #[case] lost: bool,
    ) {
        let node = failed(
            on_release(node("gpu-1", NodeStatus::Online), "v0.3.17"),
            failed_release,
        );

        let standing = Goal::Release("v0.3.18".into()).judge(&node);

        assert_eq!(matches!(standing, Standing::Lost(_)), lost);
    }

    #[rstest]
    #[case::not_enrolled_without_a_timeout(false, None, Some(15 * 60))]
    #[case::not_enrolled_with_a_short_timeout(false, Some(60), Some(60))]
    #[case::not_enrolled_with_a_long_timeout(false, Some(3600), Some(15 * 60))]
    #[case::enrolled_without_a_timeout(true, None, None)]
    #[case::enrolled_with_a_long_timeout(true, Some(3600), Some(3600))]
    fn given_a_timeout_when_asking_how_long_to_wait_then_a_node_that_has_not_enrolled_waits_no_longer_than_its_token_lives(
        #[case] enrolled: bool,
        #[case] timeout: Option<u64>,
        #[case] expected: Option<u64>,
    ) {
        let patience = patience(timeout.map(Duration::from_secs), enrolled);

        assert_eq!(patience, expected.map(Duration::from_secs));
    }

    #[test]
    fn given_a_node_that_never_enrolled_when_the_wait_is_spent_then_it_times_out_and_says_the_token_may_have_expired()
     {
        let error = timed_out(
            "gpu-1 hasn't enrolled",
            "15 min 0 s",
            false,
            "gpu-1",
            &Goal::Online,
            &context(&[]),
        );

        let error = anyhow::Error::new(error);
        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::Timeout);
        assert_eq!(report.message, "gpu-1 hasn't enrolled after 15 min 0 s.");
        let hint = report.hint.unwrap();
        assert!(hint.contains("expired"), "{hint}");
        assert!(hint.contains("tracel metabolic nodes add gpu-1"), "{hint}");
    }

    #[test]
    fn given_a_node_that_enrolled_when_the_wait_is_spent_then_the_hint_waits_for_it_again_there() {
        let context = context(&["--project", "acme/chat"]);

        let error = timed_out(
            "gpu-1 is offline",
            "2 min 0 s",
            true,
            "gpu-1",
            &Goal::Online,
            &context,
        );

        let error = anyhow::Error::new(error);
        let hint = ErrorReport::new(&error).hint.unwrap();
        assert!(
            hint.contains("tracel metabolic nodes wait gpu-1 --project acme/chat"),
            "{hint}"
        );
    }
}
