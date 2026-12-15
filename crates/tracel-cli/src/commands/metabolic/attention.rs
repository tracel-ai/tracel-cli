use std::fmt;

use serde::Serialize;
use tracel_client::console::metabolic::{
    InstancePhase, LendingPhase, MetabolicNodeResponse, NodeStatus,
};

use super::placement::{Placed, placed};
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

/// What needs attention in a cluster of `nodes`, in the order the Tracel Console lists it:
/// faulted instances, stalled ones, then nodes that are offline, failed to upgrade or refused
/// to lend their cards.
pub fn attention(nodes: &[MetabolicNodeResponse]) -> Vec<Attention> {
    let instances: Vec<Placed<'_>> = placed(nodes).collect();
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
    let last_seen_at = node.last_seen_at.clone()?;
    let mut only_here: Vec<String> = Vec::new();
    for here in instances.iter().filter(|placed| placed.node.id == node.id) {
        let program = &here.instance;
        let served_elsewhere = instances.iter().any(|other| {
            other.node.id != node.id
                && other.instance.program_id == program.program_id
                && other.serves()
        });
        if !served_elsewhere && !only_here.contains(&program.name) {
            only_here.push(program.name.clone());
        }
    }
    Some(Attention::Offline {
        node: node.name.clone(),
        last_seen_at,
        only_here,
    })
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
        match self {
            Self::Faulted {
                node,
                program,
                code,
                message,
            } => {
                write!(f, "{program} faulted on {node}")?;
                match (message, code) {
                    (Some(message), _) => write!(f, ": {}.", sentence(message)),
                    (None, Some(code)) => write!(f, " ({code})."),
                    (None, None) => write!(f, "."),
                }
            }
            Self::Stalled {
                node,
                program,
                since,
            } => write!(
                f,
                "{program} has loaded nothing more on {node} since {}.",
                when(since)
            ),
            Self::Offline {
                node,
                last_seen_at,
                only_here,
            } => {
                match elapsed(last_seen_at, None) {
                    Some(ago) => write!(f, "{node} is offline, last seen {ago} ago")?,
                    None => write!(f, "{node} is offline, last seen {}", when(last_seen_at))?,
                }
                match only_here.as_slice() {
                    [] => write!(f, "."),
                    programs => write!(f, ", and nothing else serves {}.", programs.join(", ")),
                }
            }
            Self::UpgradeFailed {
                node,
                version,
                message,
                ..
            } => write!(
                f,
                "{node} failed to upgrade to {version}: {}.",
                sentence(message)
            ),
            Self::LendingRefused {
                node,
                devices,
                reason,
            } => {
                write!(f, "{node} refused to lend {}", devices.join(", "))?;
                match reason {
                    Some(reason) => write!(f, ": {}.", sentence(reason)),
                    None => write!(f, "."),
                }
            }
        }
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
        ComputeGroupResponse, FailedUpgradeResponse, GroupDeviceResponse, NodeLendingResponse,
        NodeUpgradeResponse, ProgramInstanceResponse,
    };

    use super::*;

    fn node(name: &str, status: NodeStatus) -> MetabolicNodeResponse {
        MetabolicNodeResponse {
            id: format!("id-of-{name}"),
            name: name.into(),
            status,
            last_seen_at: Some("2026-12-15T09:00:00Z".into()),
            facts: None,
            groups: Vec::new(),
            upgrade: NodeUpgradeResponse { last_failure: None },
            lending: None,
        }
    }

    fn instance(program: &str, phase: InstancePhase) -> ProgramInstanceResponse {
        ProgramInstanceResponse {
            program_id: format!("id-of-{program}"),
            name: program.into(),
            phase: Some(phase),
            fault_code: None,
            fault_message: None,
            stalled_since: None,
            last_load: None,
        }
    }

    fn serving(
        mut node: MetabolicNodeResponse,
        instances: impl IntoIterator<Item = ProgramInstanceResponse>,
    ) -> MetabolicNodeResponse {
        node.groups.push(ComputeGroupResponse {
            devices: vec![GroupDeviceResponse::Own("cuda:0".into())],
            instances: instances.into_iter().collect(),
        });
        node
    }

    fn stalled(mut instance: ProgramInstanceResponse) -> ProgramInstanceResponse {
        instance.stalled_since = Some("2026-12-15T10:00:00Z".into());
        instance
    }

    fn failed_upgrade(mut node: MetabolicNodeResponse) -> MetabolicNodeResponse {
        node.upgrade.last_failure = Some(FailedUpgradeResponse {
            version: "v0.3.17".into(),
            code: "download_failed".into(),
            message: "The release could not be downloaded.".into(),
            failed_at: "2026-12-15T08:00:00Z".into(),
        });
        node
    }

    fn lending(mut node: MetabolicNodeResponse, phase: LendingPhase) -> MetabolicNodeResponse {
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

    #[test]
    fn given_every_kind_of_trouble_when_judging_the_cluster_then_faults_come_first_and_refused_lending_last()
     {
        let nodes = [
            lending(node("gpu-1", NodeStatus::Online), LendingPhase::Refused),
            failed_upgrade(node("gpu-2", NodeStatus::Online)),
            node("gpu-3", NodeStatus::Offline),
            serving(
                node("gpu-4", NodeStatus::Online),
                [stalled(instance("triage", InstancePhase::LoadingWeights))],
            ),
            serving(
                node("gpu-5", NodeStatus::Online),
                [instance("support", InstancePhase::Faulted)],
            ),
        ];

        let attention = attention(&nodes);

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
            [stalled(instance("support", InstancePhase::Faulted))],
        )];

        let attention = attention(&nodes);

        assert_eq!(reasons(&attention), [("faulted", "gpu-1")]);
    }

    #[test]
    fn given_an_offline_node_never_seen_when_judging_the_cluster_then_it_needs_no_attention() {
        let mut never_seen = node("gpu-1", NodeStatus::Offline);
        never_seen.last_seen_at = None;

        let attention = attention(&[never_seen]);

        assert_eq!(attention, []);
    }

    #[rstest]
    #[case::waiting(LendingPhase::Waiting)]
    #[case::lent(LendingPhase::Lent)]
    fn given_lending_that_was_not_refused_when_judging_the_cluster_then_it_needs_no_attention(
        #[case] phase: LendingPhase,
    ) {
        let nodes = [lending(node("gpu-1", NodeStatus::Online), phase)];

        let attention = attention(&nodes);

        assert_eq!(attention, []);
    }

    #[rstest]
    #[case::online(NodeStatus::Online)]
    #[case::enrolled(NodeStatus::Enrolled)]
    #[case::draining(NodeStatus::Draining)]
    #[case::revoked(NodeStatus::Revoked)]
    fn given_ready_nodes_that_are_not_offline_when_judging_the_cluster_then_nothing_needs_attention(
        #[case] status: NodeStatus,
    ) {
        let nodes = [serving(
            node("gpu-1", status),
            [instance("support", InstancePhase::Ready)],
        )];

        let attention = attention(&nodes);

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

        let attention = attention(&nodes);

        let Some(Attention::Offline {
            only_here: found, ..
        }) = attention.first()
        else {
            panic!("{attention:?}");
        };
        assert_eq!(found, only_here);
    }
}
