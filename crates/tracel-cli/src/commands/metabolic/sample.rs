//! A cluster for the tests of several modules.

use serde_json::Map;
use tracel_client::console::metabolic::{
    ComputeGroupResponse, GroupDeviceResponse, InstancePhase, MetabolicClusterKeyResponse,
    MetabolicNodeResponse, MetabolicProgramResponse, NodeStatus, NodeUpgradeResponse,
    ProgramInstanceResponse,
};

/// The node `name`, with id "id-of-`name`", that was last seen at 9:00 on 2026-12-15 and holds
/// nothing.
pub fn node(name: &str, status: NodeStatus) -> MetabolicNodeResponse {
    MetabolicNodeResponse {
        id: format!("id-of-{name}"),
        name: name.into(),
        status,
        last_seen_at: Some("2026-12-15T09:00:00Z".into()),
        facts: None,
        groups: Vec::new(),
        controller_node_id: None,
        upgrade: NodeUpgradeResponse {
            available_version: None,
            requested: None,
            last_failure: None,
        },
        lending: None,
    }
}

/// An instance of the program `program`, with id "id-of-`program`", in `phase`.
pub fn instance(program: &str, phase: InstancePhase) -> ProgramInstanceResponse {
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

/// `node` with one group, of the card "cuda:0", that runs `instances`.
pub fn serving(
    mut node: MetabolicNodeResponse,
    instances: impl IntoIterator<Item = ProgramInstanceResponse>,
) -> MetabolicNodeResponse {
    node.groups.push(ComputeGroupResponse {
        devices: vec![GroupDeviceResponse::Own("cuda:0".into())],
        instances: instances.into_iter().collect(),
    });
    node
}

/// `node` with a card that the node `lender` lends it added to each of its groups.
pub fn borrowing(mut node: MetabolicNodeResponse, lender: &str) -> MetabolicNodeResponse {
    for group in &mut node.groups {
        group.devices.push(GroupDeviceResponse::Lent {
            node_id: format!("id-of-{lender}"),
            label: "cuda:0".into(),
        });
    }
    node
}

/// The program `name`, with id "id-of-`name`", that a node holds.
pub fn program(name: &str) -> MetabolicProgramResponse {
    MetabolicProgramResponse {
        id: format!("id-of-{name}"),
        name: name.into(),
        model_version: None,
        model_version_id: "version".into(),
        settings: Map::new(),
        in_use: true,
    }
}

/// The key `name`, with id "id-of-`name`", that was created at 9:00 on 2026-12-15 and never
/// expires.
pub fn key(name: &str) -> MetabolicClusterKeyResponse {
    MetabolicClusterKeyResponse {
        id: format!("id-of-{name}"),
        name: name.into(),
        display_prefix: "tcl_ck_k3x9".into(),
        created_by: None,
        created_at: "2026-12-15T09:00:00Z".into(),
        expires_at: None,
        revoked_at: None,
    }
}
