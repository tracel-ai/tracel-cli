use std::fmt;

use serde::Serialize;
use tracel_client::console::metabolic::{
    InstancePhase, LendingPhase, MetabolicNodeResponse, NodeStatus,
};

use super::placement::Placed;
use crate::ui::{elapsed, when};

/// Why part of a cluster needs attention.
#[derive(Serialize, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Attention {
    /// An instance faulted. It stays faulted until its node is changed again.
    Faulted {
        node: String,
        program: String,
        code: Option<String>,
        message: Option<String>,
    },
    /// An instance has loaded nothing more since `since`.
    Stalled {
        node: String,
        program: String,
        since: String,
    },
    /// A node that was connected is not. `only_here` are its programs that no other node
    /// serves.
    Offline {
        node: String,
        last_seen_at: String,
        only_here: Vec<String>,
    },
    UpgradeFailed {
        node: String,
        version: String,
        code: String,
        message: String,
        failed_at: String,
    },
    /// A node refused to lend the cards `devices` to another node.
    LendingRefused {
        node: String,
        devices: Vec<String>,
        reason: Option<String>,
    },
}

impl Attention {
    /// What needs attention in a cluster of `nodes`, in the order the Tracel Console lists it:
    /// faulted instances, stalled ones, then nodes that are offline, failed to upgrade or
    /// refused to lend their cards.
    pub fn of(nodes: &[MetabolicNodeResponse]) -> Vec<Self> {
        let instances: Vec<Placed<'_>> = Placed::all(nodes).collect();
        let faulted = instances.iter().filter_map(faulted);
        let stalled = instances.iter().filter_map(stalled);
        let offline = nodes.iter().filter_map(|node| offline(node, &instances));
        let upgrade_failed = nodes.iter().filter_map(upgrade_failed);
        let lending_refused = nodes.iter().filter_map(lending_refused);
        faulted
            .chain(stalled)
            .chain(offline)
            .chain(upgrade_failed)
            .chain(lending_refused)
            .collect()
    }
}

fn faulted(placed: &Placed<'_>) -> Option<Attention> {
    let instance = placed.instance;
    (instance.phase == Some(InstancePhase::Faulted)).then(|| Attention::Faulted {
        node: placed.node.name.clone(),
        program: instance.name.clone(),
        code: instance.fault_code.clone(),
        message: instance.fault_message.clone(),
    })
}

fn stalled(placed: &Placed<'_>) -> Option<Attention> {
    let instance = placed.instance;
    if instance.phase == Some(InstancePhase::Faulted) {
        return None;
    }
    Some(Attention::Stalled {
        node: placed.node.name.clone(),
        program: instance.name.clone(),
        since: instance.stalled_since.clone()?,
    })
}

/// A node seen once and offline since, with what stops serving because of it.
fn offline(node: &MetabolicNodeResponse, instances: &[Placed<'_>]) -> Option<Attention> {
    if node.status != NodeStatus::Offline {
        return None;
    }
    Some(Attention::Offline {
        node: node.name.clone(),
        last_seen_at: node.last_seen_at.clone()?,
        only_here: only_here(node, instances),
    })
}

/// The programs `node` runs that no other node serves, each once.
fn only_here(node: &MetabolicNodeResponse, instances: &[Placed<'_>]) -> Vec<String> {
    let mut programs: Vec<String> = Vec::new();
    for here in instances.iter().filter(|placed| placed.node.id == node.id) {
        let program = here.instance;
        let served_elsewhere = instances.iter().any(|other| {
            other.node.id != node.id
                && other.instance.program_id == program.program_id
                && other.serves()
        });
        if !served_elsewhere && !programs.contains(&program.name) {
            programs.push(program.name.clone());
        }
    }
    programs
}

fn upgrade_failed(node: &MetabolicNodeResponse) -> Option<Attention> {
    let failure = node.upgrade.last_failure.clone()?;
    Some(Attention::UpgradeFailed {
        node: node.name.clone(),
        version: failure.version,
        code: failure.code,
        message: failure.message,
        failed_at: failure.failed_at,
    })
}

fn lending_refused(node: &MetabolicNodeResponse) -> Option<Attention> {
    let lending = node.lending.as_ref()?;
    (lending.phase == LendingPhase::Refused).then(|| Attention::LendingRefused {
        node: node.name.clone(),
        devices: lending.devices.clone(),
        reason: lending.refusal_reason.clone(),
    })
}

impl fmt::Display for Attention {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Faulted {
                node,
                program,
                code,
                message,
            } => faulted_text(node, program, code.as_deref(), message.as_deref()),
            Self::Stalled {
                node,
                program,
                since,
            } => format!(
                "{program} has loaded nothing more on {node} since {}.",
                when(since)
            ),
            Self::Offline {
                node,
                last_seen_at,
                only_here,
            } => offline_text(node, last_seen_at, only_here),
            Self::UpgradeFailed {
                node,
                version,
                message,
                ..
            } => format!(
                "{node} failed to upgrade to {version}: {}.",
                sentence(message)
            ),
            Self::LendingRefused {
                node,
                devices,
                reason,
            } => refused_text(node, devices, reason.as_deref()),
        };
        f.write_str(&text)
    }
}

fn faulted_text(node: &str, program: &str, code: Option<&str>, message: Option<&str>) -> String {
    let fault = format!("{program} faulted on {node}");
    match (message, code) {
        (Some(message), _) => format!("{fault}: {}.", sentence(message)),
        (None, Some(code)) => format!("{fault} ({code})."),
        (None, None) => format!("{fault}."),
    }
}

fn offline_text(node: &str, last_seen_at: &str, only_here: &[String]) -> String {
    let last_seen = match elapsed(last_seen_at, None) {
        Some(ago) => format!("{ago} ago"),
        None => when(last_seen_at),
    };
    let offline = format!("{node} is offline, last seen {last_seen}");
    match only_here {
        [] => format!("{offline}."),
        programs => format!(
            "{offline}, and nothing else serves {}.",
            programs.join(", ")
        ),
    }
}

fn refused_text(node: &str, devices: &[String], reason: Option<&str>) -> String {
    let refused = format!("{node} refused to lend {}", devices.join(", "));
    match reason {
        Some(reason) => format!("{refused}: {}.", sentence(reason)),
        None => format!("{refused}."),
    }
}

/// `text` without the full stop it may end on, to end a sentence of ours.
fn sentence(text: &str) -> &str {
    text.trim_end().trim_end_matches('.')
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::metabolic::{
        FailedUpgradeResponse, NodeLendingResponse, ProgramInstanceResponse,
    };

    use super::*;
    use crate::commands::metabolic::sample::{instance, node, serving};

    fn with_stall(mut instance: ProgramInstanceResponse) -> ProgramInstanceResponse {
        instance.stalled_since = Some("2026-12-15T10:00:00Z".into());
        instance
    }

    fn with_failed_upgrade(mut node: MetabolicNodeResponse) -> MetabolicNodeResponse {
        node.upgrade.last_failure = Some(FailedUpgradeResponse {
            version: "v0.3.17".into(),
            code: "download_failed".into(),
            message: "The release could not be downloaded.".into(),
            failed_at: "2026-12-15T08:00:00Z".into(),
        });
        node
    }

    fn with_lending(mut node: MetabolicNodeResponse, phase: LendingPhase) -> MetabolicNodeResponse {
        node.lending = Some(NodeLendingResponse {
            devices: vec!["gpu-3:cuda:0".into()],
            phase,
            refusal_reason: Some("The card is in use.".into()),
        });
        node
    }

    fn reasons(attention: &[Attention]) -> Vec<(&'static str, &str)> {
        attention
            .iter()
            .map(|attention| match attention {
                Attention::Faulted { node, .. } => ("faulted", node.as_str()),
                Attention::Stalled { node, .. } => ("stalled", node.as_str()),
                Attention::Offline { node, .. } => ("offline", node.as_str()),
                Attention::UpgradeFailed { node, .. } => ("upgrade_failed", node.as_str()),
                Attention::LendingRefused { node, .. } => ("lending_refused", node.as_str()),
            })
            .collect()
    }

    fn faulted_with(code: Option<&str>, message: Option<&str>) -> Attention {
        Attention::Faulted {
            node: "gpu-1".into(),
            program: "support".into(),
            code: code.map(String::from),
            message: message.map(String::from),
        }
    }

    fn offline_with(last_seen_at: &str, only_here: &[&str]) -> Attention {
        Attention::Offline {
            node: "gpu-1".into(),
            last_seen_at: last_seen_at.into(),
            only_here: only_here
                .iter()
                .map(|program| program.to_string())
                .collect(),
        }
    }

    fn refused_with(reason: Option<&str>) -> Attention {
        Attention::LendingRefused {
            node: "gpu-1".into(),
            devices: vec!["gpu-3:cuda:0".into()],
            reason: reason.map(String::from),
        }
    }

    #[test]
    fn given_every_kind_of_trouble_when_judging_the_cluster_then_faults_come_first_and_refused_lending_last()
     {
        let nodes = [
            with_lending(node("gpu-1", NodeStatus::Online), LendingPhase::Refused),
            with_failed_upgrade(node("gpu-2", NodeStatus::Online)),
            node("gpu-3", NodeStatus::Offline),
            serving(
                node("gpu-4", NodeStatus::Online),
                [with_stall(instance(
                    "triage",
                    InstancePhase::LoadingWeights,
                ))],
            ),
            serving(
                node("gpu-5", NodeStatus::Online),
                [instance("support", InstancePhase::Faulted)],
            ),
        ];

        let attention = Attention::of(&nodes);

        assert_eq!(
            reasons(&attention),
            [
                ("faulted", "gpu-5"),
                ("stalled", "gpu-4"),
                ("offline", "gpu-3"),
                ("upgrade_failed", "gpu-2"),
                ("lending_refused", "gpu-1"),
            ]
        );
    }

    #[test]
    fn given_a_faulted_instance_that_also_stalled_when_judging_the_cluster_then_it_is_only_faulted()
    {
        let nodes = [serving(
            node("gpu-1", NodeStatus::Online),
            [with_stall(instance("support", InstancePhase::Faulted))],
        )];

        let attention = Attention::of(&nodes);

        assert_eq!(reasons(&attention), [("faulted", "gpu-1")]);
    }

    #[test]
    fn given_an_offline_node_never_seen_when_judging_the_cluster_then_it_needs_no_attention() {
        let mut never_seen = node("gpu-1", NodeStatus::Offline);
        never_seen.last_seen_at = None;

        let attention = Attention::of(&[never_seen]);

        assert_eq!(attention, []);
    }

    #[rstest]
    #[case::waiting(LendingPhase::Waiting)]
    #[case::lent(LendingPhase::Lent)]
    fn given_lending_that_was_not_refused_when_judging_the_cluster_then_it_needs_no_attention(
        #[case] phase: LendingPhase,
    ) {
        let nodes = [with_lending(node("gpu-1", NodeStatus::Online), phase)];

        let attention = Attention::of(&nodes);

        assert_eq!(attention, []);
    }

    #[rstest]
    #[case::online(NodeStatus::Online)]
    #[case::draining(NodeStatus::Draining)]
    fn given_a_ready_node_that_is_not_offline_when_judging_the_cluster_then_nothing_needs_attention(
        #[case] status: NodeStatus,
    ) {
        let nodes = [serving(
            node("gpu-1", status),
            [instance("support", InstancePhase::Ready)],
        )];

        let attention = Attention::of(&nodes);

        assert_eq!(attention, []);
    }

    #[rstest]
    #[case::served_elsewhere(NodeStatus::Online, InstancePhase::Ready, &[])]
    #[case::elsewhere_but_loading(NodeStatus::Online, InstancePhase::Downloading, &["support"])]
    #[case::elsewhere_but_offline(NodeStatus::Offline, InstancePhase::Ready, &["support"])]
    fn given_an_offline_node_when_judging_the_cluster_then_it_names_the_programs_no_other_node_serves(
        #[case] other_status: NodeStatus,
        #[case] other_phase: InstancePhase,
        #[case] only_here: &[&str],
    ) {
        let nodes = [
            serving(
                node("gpu-1", NodeStatus::Offline),
                [instance("support", InstancePhase::Ready)],
            ),
            serving(
                node("gpu-2", other_status),
                [instance("support", other_phase)],
            ),
        ];

        let attention = Attention::of(&nodes);

        let Some(Attention::Offline {
            only_here: found, ..
        }) = attention.first()
        else {
            panic!("{attention:?}");
        };
        assert_eq!(found, only_here);
    }

    #[rstest]
    #[case::fault_with_a_message(
        faulted_with(Some("oom"), Some("Out of memory.")),
        "support faulted on gpu-1: Out of memory."
    )]
    #[case::fault_with_only_a_code(
        faulted_with(Some("oom"), None),
        "support faulted on gpu-1 (oom)."
    )]
    #[case::fault_with_nothing_said(faulted_with(None, None), "support faulted on gpu-1.")]
    #[case::stall(
        Attention::Stalled {
            node: "gpu-1".into(),
            program: "support".into(),
            since: "recently".into(),
        },
        "support has loaded nothing more on gpu-1 since recently."
    )]
    #[case::offline_serving_nothing_alone(
        offline_with("a while ago", &[]),
        "gpu-1 is offline, last seen a while ago."
    )]
    #[case::offline_serving_programs_alone(
        offline_with("a while ago", &["support", "triage"]),
        "gpu-1 is offline, last seen a while ago, and nothing else serves support, triage."
    )]
    #[case::failed_upgrade(
        Attention::UpgradeFailed {
            node: "gpu-1".into(),
            version: "v0.3.17".into(),
            code: "download_failed".into(),
            message: "The release could not be downloaded.".into(),
            failed_at: "2026-12-15T08:00:00Z".into(),
        },
        "gpu-1 failed to upgrade to v0.3.17: The release could not be downloaded."
    )]
    #[case::refusal_with_a_reason(
        refused_with(Some("The card is in use.")),
        "gpu-1 refused to lend gpu-3:cuda:0: The card is in use."
    )]
    #[case::refusal_without_a_reason(refused_with(None), "gpu-1 refused to lend gpu-3:cuda:0.")]
    fn given_something_that_needs_attention_when_saying_it_then_it_reads_as_one_sentence(
        #[case] attention: Attention,
        #[case] expected: &str,
    ) {
        let text = attention.to_string();

        assert_eq!(text, expected);
    }

    #[test]
    fn given_a_node_last_seen_a_moment_ago_when_saying_it_is_offline_then_it_says_how_long_ago() {
        let just_now = chrono::Utc::now().to_rfc3339();

        let text = offline_with(&just_now, &[]).to_string();

        assert!(
            text.starts_with("gpu-1 is offline, last seen ") && text.ends_with(" s ago."),
            "{text}"
        );
    }
}
