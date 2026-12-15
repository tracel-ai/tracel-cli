use std::collections::HashMap;
use std::time::Duration;

use tracel_client::console::metabolic::{
    ComputeGroupResponse, GroupDeviceResponse, InstanceLoadResponse, InstancePhase,
    MetabolicNodeResponse, NodeStatus, ProgramInstanceResponse,
};

use crate::ui::duration;

/// A program's instance on the cards of a node's group.
pub struct Placed<'a> {
    pub node: &'a MetabolicNodeResponse,
    pub group: &'a ComputeGroupResponse,
    pub instance: &'a ProgramInstanceResponse,
}

impl Placed<'_> {
    /// Whether it answers requests now: ready, on a node that is online.
    pub fn serves(&self) -> bool {
        self.node.status == NodeStatus::Online && self.instance.phase == Some(InstancePhase::Ready)
    }
}

/// Every instance placed on `nodes`, node by node.
pub fn placed(nodes: &[MetabolicNodeResponse]) -> impl Iterator<Item = Placed<'_>> {
    nodes.iter().flat_map(placed_on)
}

/// Every instance placed on `node`.
pub fn placed_on(node: &MetabolicNodeResponse) -> impl Iterator<Item = Placed<'_>> {
    node.groups.iter().flat_map(move |group| {
        group.instances.iter().map(move |instance| Placed {
            node,
            group,
            instance,
        })
    })
}

/// The names of a cluster's nodes by their id, to say whose card another node borrows.
pub struct NodeNames(HashMap<String, String>);

impl NodeNames {
    pub fn of(nodes: &[MetabolicNodeResponse]) -> Self {
        Self(
            nodes
                .iter()
                .map(|node| (node.id.clone(), node.name.clone()))
                .collect(),
        )
    }

    /// The cards of `group`, a borrowed one followed by the node that lends it.
    pub fn cards(&self, group: &ComputeGroupResponse) -> Vec<String> {
        group
            .devices
            .iter()
            .map(|device| match device {
                GroupDeviceResponse::Own(label) => label.clone(),
                GroupDeviceResponse::Lent { node_id, label } => {
                    let lender = self.0.get(node_id).unwrap_or(node_id);
                    format!("{label} of {lender}")
                }
            })
            .collect()
    }
}

/// Say what an instance is doing, "loading weights" for `loading_weights`, or "-" when its
/// node reports nothing.
pub fn phase_name(phase: Option<&InstancePhase>) -> String {
    phase.map_or_else(|| "-".into(), |phase| phase.to_string().replace('_', " "))
}

/// Say how a load went, such as "cold start, 5 min 41 s".
pub fn load_text(load: Option<&InstanceLoadResponse>) -> String {
    let Some(load) = load else {
        return "-".into();
    };
    let took = duration(Duration::from_millis(load.took_ms));
    match &load.start {
        Some(start) => format!("{start} start, {took}"),
        None => took,
    }
}
