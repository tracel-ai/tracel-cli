use std::collections::HashMap;

use tracel_client::console::metabolic::{
    ComputeGroupResponse, GroupDeviceResponse, InstancePhase, MetabolicNodeResponse, NodeStatus,
    ProgramInstanceResponse,
};

/// A program's instance on the cards of a node's group.
pub struct Placed<'a> {
    pub node: &'a MetabolicNodeResponse,
    pub group: &'a ComputeGroupResponse,
    pub instance: &'a ProgramInstanceResponse,
}

impl<'a> Placed<'a> {
    /// Every instance placed on `nodes`, node by node.
    pub fn all(nodes: &'a [MetabolicNodeResponse]) -> impl Iterator<Item = Placed<'a>> {
        nodes.iter().flat_map(Self::on)
    }

    /// Every instance placed on `node`.
    pub fn on(node: &'a MetabolicNodeResponse) -> impl Iterator<Item = Placed<'a>> {
        node.groups.iter().flat_map(move |group| {
            group.instances.iter().map(move |instance| Placed {
                node,
                group,
                instance,
            })
        })
    }

    /// Whether it answers requests now: ready, on a node that is online.
    pub fn serves(&self) -> bool {
        self.node.status == NodeStatus::Online && self.instance.phase == Some(InstancePhase::Ready)
    }

    /// Whether it goes down with the node `node_id`: it is on that node, or on a card that
    /// node lends.
    pub fn uses(&self, node_id: &str) -> bool {
        self.node.id == node_id
            || self
                .group
                .devices
                .iter()
                .any(|device| is_lent_by(device, node_id))
    }

    /// Whether nothing of its group is left without the node `node_id`: it is on that node, or
    /// every card of its group is one that node lends.
    pub fn goes_with(&self, node_id: &str) -> bool {
        self.node.id == node_id
            || self
                .group
                .devices
                .iter()
                .all(|device| is_lent_by(device, node_id))
    }

    /// The programs of `instances`, each once.
    pub fn programs(instances: impl Iterator<Item = &'a ProgramInstanceResponse>) -> Vec<String> {
        let mut programs: Vec<String> = Vec::new();
        for instance in instances {
            if !programs.contains(&instance.name) {
                programs.push(instance.name.clone());
            }
        }
        programs
    }

    /// The programs of the `counted` instances that use `node` which no instance of
    /// `placements` serves without it, each once.
    pub fn only_on(
        node: &MetabolicNodeResponse,
        placements: &[Placed<'a>],
        counted: impl Fn(&Placed<'_>) -> bool,
    ) -> Vec<String> {
        let served_elsewhere = |program: &str| {
            placements.iter().any(|other| {
                !other.uses(&node.id) && other.instance.program_id == program && other.serves()
            })
        };
        Placed::programs(
            placements
                .iter()
                .filter(|here| {
                    here.uses(&node.id)
                        && counted(here)
                        && !served_elsewhere(&here.instance.program_id)
                })
                .map(|here| here.instance),
        )
    }

    /// The programs that stop serving when `node` does, each once: those that serve on it or
    /// on a card it lends, and nowhere else among `nodes`.
    pub fn stopping_with(
        node: &MetabolicNodeResponse,
        nodes: &'a [MetabolicNodeResponse],
    ) -> Vec<String> {
        let placements: Vec<Placed<'a>> = Placed::all(nodes).collect();
        Placed::only_on(node, &placements, |placed| placed.serves())
    }
}

fn is_lent_by(device: &GroupDeviceResponse, node_id: &str) -> bool {
    matches!(device, GroupDeviceResponse::Lent { node_id: lender, .. } if lender == node_id)
}

/// The names of a cluster's nodes by their id, to say whose card another node borrows.
pub struct NodeNames(pub HashMap<String, String>);

impl NodeNames {
    pub fn of(nodes: &[MetabolicNodeResponse]) -> Self {
        Self(
            nodes
                .iter()
                .map(|node| (node.id.clone(), node.name.clone()))
                .collect(),
        )
    }

    /// The cards of `group`, a borrowed one followed by the node that lends it, or by its id
    /// when no node of the cluster has it.
    pub fn cards(&self, group: &ComputeGroupResponse) -> Vec<String> {
        group
            .devices
            .iter()
            .map(|device| match device {
                GroupDeviceResponse::Own(label) => label.clone(),
                GroupDeviceResponse::Lent { node_id, label } => {
                    format!("{label} of {}", self.0.get(node_id).unwrap_or(node_id))
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::commands::metabolic::sample::{borrowing, instance, node, serving};

    #[rstest]
    #[case::ready_on_an_online_node(NodeStatus::Online, InstancePhase::Ready, true)]
    #[case::ready_on_an_offline_node(NodeStatus::Offline, InstancePhase::Ready, false)]
    #[case::still_loading(NodeStatus::Online, InstancePhase::LoadingWeights, false)]
    fn given_an_instance_when_asking_whether_it_serves_then_it_is_ready_on_an_online_node(
        #[case] status: NodeStatus,
        #[case] phase: InstancePhase,
        #[case] expected: bool,
    ) {
        let node = serving(node("gpu-1", status), [instance("support", phase)]);

        let serves = Placed::on(&node).all(|placed| placed.serves());

        assert_eq!(serves, expected);
    }

    #[rstest]
    #[case::only_node_serving_it(&["gpu-1"], "gpu-1", &["support"])]
    #[case::another_node_serves_it_too(&["gpu-1", "gpu-2"], "gpu-1", &[])]
    #[case::another_node_that_does_not_serve_it(&["gpu-1", "gpu-3"], "gpu-1", &["support"])]
    #[case::node_that_serves_nothing(&["gpu-1"], "gpu-2", &[])]
    fn given_a_program_served_by_some_nodes_when_asking_what_stops_with_a_node_then_only_what_no_other_node_serves_does(
        #[case] serving_nodes: &[&str],
        #[case] stopping: &str,
        #[case] expected: &[&str],
    ) {
        let nodes: Vec<MetabolicNodeResponse> = ["gpu-1", "gpu-2", "gpu-3"]
            .into_iter()
            .map(|name| {
                let status = match name {
                    "gpu-3" => NodeStatus::Offline,
                    _ => NodeStatus::Online,
                };
                match serving_nodes.contains(&name) {
                    true => serving(
                        node(name, status),
                        [instance("support", InstancePhase::Ready)],
                    ),
                    false => node(name, status),
                }
            })
            .collect();
        let stopping = nodes.iter().find(|node| node.name == stopping).unwrap();

        let programs = Placed::stopping_with(stopping, &nodes);

        assert_eq!(programs, expected);
    }

    #[test]
    fn given_a_node_that_does_not_answer_when_asking_what_stops_with_it_then_nothing_does() {
        let offline = serving(
            node("gpu-1", NodeStatus::Offline),
            [instance("support", InstancePhase::Ready)],
        );
        let nodes = [offline];

        let programs = Placed::stopping_with(&nodes[0], &nodes);

        assert!(programs.is_empty());
    }

    #[rstest]
    #[case::the_only_one(false, &["support"])]
    #[case::another_serves_it_on_its_own_cards(true, &[])]
    fn given_a_program_on_a_lent_card_when_asking_what_stops_with_the_lender_then_it_does_unless_served_without_it(
        #[case] served_elsewhere: bool,
        #[case] expected: &[&str],
    ) {
        let borrower = borrowing(
            serving(
                node("gpu-1", NodeStatus::Online),
                [instance("support", InstancePhase::Ready)],
            ),
            "gpu-2",
        );
        let other = match served_elsewhere {
            true => serving(
                node("gpu-3", NodeStatus::Online),
                [instance("support", InstancePhase::Ready)],
            ),
            false => node("gpu-3", NodeStatus::Online),
        };
        let nodes = [borrower, node("gpu-2", NodeStatus::Online), other];

        let programs = Placed::stopping_with(&nodes[1], &nodes);

        assert_eq!(programs, expected);
    }

    #[test]
    fn given_nodes_with_instances_when_listing_every_placement_then_it_goes_node_by_node() {
        let nodes = [
            serving(
                node("gpu-1", NodeStatus::Online),
                [
                    instance("support", InstancePhase::Ready),
                    instance("triage", InstancePhase::Ready),
                ],
            ),
            node("gpu-2", NodeStatus::Online),
            serving(
                node("gpu-3", NodeStatus::Online),
                [instance("support", InstancePhase::Ready)],
            ),
        ];

        let placements: Vec<(&str, &str)> = Placed::all(&nodes)
            .map(|placed| (placed.node.name.as_str(), placed.instance.name.as_str()))
            .collect();

        assert_eq!(
            placements,
            [
                ("gpu-1", "support"),
                ("gpu-1", "triage"),
                ("gpu-3", "support")
            ]
        );
    }

    #[rstest]
    #[case::lent_by_a_node_of_the_cluster("id-of-gpu-2", "cuda:1 of gpu-2")]
    #[case::lent_by_an_unknown_node("id-of-gpu-9", "cuda:1 of id-of-gpu-9")]
    fn given_a_card_lent_by_another_node_when_naming_the_cards_of_a_group_then_the_lender_follows_it(
        #[case] lender: &str,
        #[case] expected: &str,
    ) {
        let nodes = [
            node("gpu-1", NodeStatus::Online),
            node("gpu-2", NodeStatus::Online),
        ];
        let group = ComputeGroupResponse {
            devices: vec![
                GroupDeviceResponse::Own("cuda:0".into()),
                GroupDeviceResponse::Lent {
                    node_id: lender.into(),
                    label: "cuda:1".into(),
                },
            ],
            instances: Vec::new(),
        };

        let cards = NodeNames::of(&nodes).cards(&group);

        assert_eq!(cards, ["cuda:0", expected]);
    }
}
