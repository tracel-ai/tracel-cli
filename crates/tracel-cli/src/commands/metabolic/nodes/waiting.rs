use std::time::{Duration, Instant};

use tracel_client::console::metabolic::{MetabolicNodeResponse, NodeStatus, UpgradePhase};

use super::add::AddNode;
use super::get::GetNode;
use super::wait::WaitForNode;
use crate::commands::metabolic::cluster::{ProjectCluster, find_node};
use crate::commands::{Poller, Reading};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::transfer::Version;
use crate::ui::{Progress, duration};

/// How long the token that enrolls a node works. The Tracel Console can't list the tokens that
/// are still waiting, so it can't say when one has expired.
const TOKEN_LIFE: Duration = Duration::from_secs(15 * 60);

/// What a wait is for.
#[derive(Debug)]
pub enum Goal {
    /// The node is connected.
    Online,
    /// The node is connected and runs this release, with no upgrade under way.
    Release(String),
}

/// How a wait stands, as the node was last read.
#[derive(Debug, PartialEq, Eq)]
enum Standing {
    Reached,
    /// The node can't reach the goal, for this reason.
    Lost(String),
    /// The goal is not reached yet, and this is where the node is.
    UnderWay(String),
}

impl Goal {
    fn judge(&self, node: &MetabolicNodeResponse) -> Standing {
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
    match &node.upgrade.requested {
        Some(requested) => Standing::UnderWay(progress(node, requested.phase.as_ref(), release)),
        None => judge_settled(node, release),
    }
}

/// Where a node is in an upgrade to `release` that is still requested, in `phase`.
fn progress(node: &MetabolicNodeResponse, phase: Option<&UpgradePhase>, release: &str) -> String {
    let name = &node.name;
    match (phase, &node.status) {
        (Some(UpgradePhase::Downloading), _) => format!("{name} is downloading {release}"),
        (Some(UpgradePhase::Restarting), _) => format!("{name} is restarting on {release}"),
        (_, NodeStatus::Online | NodeStatus::Draining) => {
            format!("{name} will upgrade to {release} when its replies in progress finish")
        }
        (_, status) => format!("{name} is {status}"),
    }
}

/// How a wait for `release` stands once no upgrade is requested any more.
fn judge_settled(node: &MetabolicNodeResponse, release: &str) -> Standing {
    let name = &node.name;
    let failure = node
        .upgrade
        .last_failure
        .as_ref()
        .filter(|failure| same_release(&failure.version, release));
    let runs_it = node.status == NodeStatus::Online
        && node
            .facts
            .as_ref()
            .is_some_and(|facts| same_release(&facts.agent_version, release));
    match failure {
        Some(failure) => Standing::Lost(format!(
            "{name} failed to upgrade to {release}: {}",
            failure.message
        )),
        None if runs_it => Standing::Reached,
        None => Standing::UnderWay(format!("{name} is {}", node.status)),
    }
}

/// Whether the releases `a` and `b` are the same one.
fn same_release(a: &str, b: &str) -> bool {
    match (a.parse::<Version>(), b.parse::<Version>()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// How long to wait, at most: the `timeout`, and for a node that hasn't enrolled no longer
/// than the token that would enroll it works.
fn patience(timeout: Option<Duration>, enrolled: bool) -> Option<Duration> {
    match (enrolled, timeout) {
        (true, timeout) => timeout,
        (false, Some(timeout)) => Some(timeout.min(TOKEN_LIFE)),
        (false, None) => Some(TOKEN_LIFE),
    }
}

/// The node among `nodes` that a wait for `value` is about: the one it has already `seen`, else
/// the one `value` names. A revoked node that only had the name is not it, since the name is
/// free for the node being waited for.
fn awaited(
    nodes: Vec<MetabolicNodeResponse>,
    value: &str,
    seen: Option<&str>,
) -> Option<MetabolicNodeResponse> {
    find_node(nodes, seen.unwrap_or(value))
        .filter(|node| seen.is_some() || node.status != NodeStatus::Revoked || node.id == value)
}

/// What a wait saw when it last read its node.
enum Sighting {
    Reached(Box<MetabolicNodeResponse>),
    Lost(String),
    /// The goal is not reached yet.
    Pending {
        standing: String,
        enrolled: bool,
    },
}

/// Waits for a node of a cluster to reach a goal.
pub struct Waiter<'a> {
    cluster: &'a ProjectCluster<'a>,
    goal: Goal,
    interval: Duration,
    timeout: Option<Duration>,
}

impl<'a> Waiter<'a> {
    pub fn new(
        cluster: &'a ProjectCluster<'a>,
        goal: Goal,
        interval: Duration,
        timeout: Option<Duration>,
    ) -> Self {
        Self {
            cluster,
            goal,
            interval,
            timeout,
        }
    }

    /// Read the node that `value` names, by id or by name, until it reaches the goal, and
    /// return it as last read. `name` is what to call it. It fails when the goal is lost, and
    /// when the time to wait is spent.
    pub fn wait(
        &self,
        value: &str,
        name: &str,
        context: &CliContext,
    ) -> anyhow::Result<MetabolicNodeResponse> {
        let spinner = context.terminal().spinner(format!("Waiting for {name}"));
        let started = Instant::now();
        let mut seen: Option<String> = None;
        let sighting = Poller::new(self.interval, self.timeout).poll(|| {
            let node = awaited(self.cluster.nodes()?, value, seen.as_deref());
            seen = node
                .as_ref()
                .map(|node| node.id.clone())
                .or_else(|| seen.take());
            Ok(self.reading(self.sight(node, name), &spinner))
        });
        spinner.clear();
        match sighting? {
            Sighting::Reached(node) => Ok(*node),
            Sighting::Lost(reason) => Err(CliError::new(ErrorKind::JobFailed, reason).into()),
            Sighting::Pending { standing, enrolled } => {
                let waited = duration(started.elapsed());
                Err(timed_out(&standing, &waited, enrolled, name, &self.goal, context).into())
            }
        }
    }

    fn sight(&self, node: Option<MetabolicNodeResponse>, name: &str) -> Sighting {
        let Some(node) = node else {
            return Sighting::Pending {
                standing: format!("{name} hasn't enrolled"),
                enrolled: false,
            };
        };
        match self.goal.judge(&node) {
            Standing::Reached => Sighting::Reached(Box::new(node)),
            Standing::Lost(reason) => Sighting::Lost(reason),
            Standing::UnderWay(standing) => Sighting::Pending {
                standing,
                enrolled: true,
            },
        }
    }

    /// What `sighting` comes to for the wait, saying on `spinner` where a pending node is.
    fn reading(&self, sighting: Sighting, spinner: &Progress) -> Reading<Sighting> {
        let Sighting::Pending { standing, enrolled } = &sighting else {
            return Reading::Settled(sighting);
        };
        spinner.set_message(standing);
        let patience = patience(self.timeout, *enrolled);
        Reading::Going(sighting, patience)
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
            "Its enrollment token may have expired. Get a new one with `{}`.",
            AddNode::again(node, context)
        ),
        (true, Goal::Online) => format!(
            "Wait for it again with `{}`.",
            context.command::<WaitForNode>(&[node])
        ),
        (true, Goal::Release(_)) => format!(
            "See how it goes with `{}`.",
            context.command::<GetNode>(&[node])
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
    #[case::waiting_for_replies_to_finish(
        NodeStatus::Online,
        "v0.3.17",
        Some(None),
        Standing::UnderWay("gpu-1 will upgrade to v0.3.18 when its replies in progress finish".into())
    )]
    #[case::offline_with_the_upgrade_still_requested(
        NodeStatus::Offline,
        "v0.3.17",
        Some(None),
        Standing::UnderWay("gpu-1 is offline".into())
    )]
    #[case::still_requested_on_the_release(
        NodeStatus::Online,
        "v0.3.18",
        Some(None),
        Standing::UnderWay("gpu-1 will upgrade to v0.3.18 when its replies in progress finish".into())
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

    #[test]
    fn given_an_earlier_failure_when_the_release_is_requested_again_then_the_wait_is_under_way() {
        let node = upgrading(
            failed(
                on_release(node("gpu-1", NodeStatus::Online), "v0.3.17"),
                "v0.3.18",
            ),
            Some(UpgradePhase::Downloading),
        );

        let standing = Goal::Release("v0.3.18".into()).judge(&node);

        assert!(matches!(standing, Standing::UnderWay(_)), "{standing:?}");
    }

    #[rstest]
    #[case::a_revoked_node_that_had_the_name("gpu-1", None, NodeStatus::Revoked, false)]
    #[case::a_revoked_node_asked_for_by_id("id-of-gpu-1", None, NodeStatus::Revoked, true)]
    #[case::a_node_revoked_while_waiting("gpu-1", Some("id-of-gpu-1"), NodeStatus::Revoked, true)]
    #[case::a_live_node("gpu-1", None, NodeStatus::Enrolled, true)]
    fn given_a_node_when_looking_for_the_one_a_wait_is_about_then_a_revoked_one_is_only_it_by_id_or_once_seen(
        #[case] value: &str,
        #[case] seen: Option<&str>,
        #[case] status: NodeStatus,
        #[case] found: bool,
    ) {
        let nodes = vec![node("gpu-1", status)];

        let awaited = awaited(nodes, value, seen);

        assert_eq!(awaited.is_some(), found);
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
        assert!(
            hint.contains("tracel metabolic nodes add gpu-1 --secret-file gpu-1.sh --force"),
            "{hint}"
        );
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

    #[test]
    fn given_an_upgrade_when_the_wait_is_spent_then_the_hint_reads_the_node() {
        let error = timed_out(
            "gpu-1 is offline",
            "2 min 0 s",
            true,
            "gpu-1",
            &Goal::Release("v0.3.18".into()),
            &context(&[]),
        );

        let error = anyhow::Error::new(error);
        let hint = ErrorReport::new(&error).hint.unwrap();
        assert!(hint.contains("tracel metabolic nodes get gpu-1"), "{hint}");
    }
}
