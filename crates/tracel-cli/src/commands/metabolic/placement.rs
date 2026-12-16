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

    /// The programs of the `counted` instances of `node` that no other node of `placements`
    /// serves, each once.
    pub fn only_on(
        node: &MetabolicNodeResponse,
        placements: &[Placed<'_>],
        counted: impl Fn(&Placed<'_>) -> bool,
    ) -> Vec<String> {
        let mut programs: Vec<String> = Vec::new();
        for here in placements
            .iter()
            .filter(|placed| placed.node.id == node.id && counted(placed))
        {
            let program = here.instance;
            let served_elsewhere = placements.iter().any(|other| {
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
    use crate::commands::metabolic::sample::{instance, node, serving};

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
