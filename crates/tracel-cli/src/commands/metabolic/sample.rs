//! A cluster for the tests of several modules.

use serde_json::{Map, Value};
use tracel_client::console::metabolic::{
    BenchConfigurationResponse, BenchPhase, ComputeGroupResponse, GroupDeviceResponse,
    InstancePhase, MetabolicClusterKeyResponse, MetabolicListedNodeBenchResponse,
    MetabolicNodeBenchResponse, MetabolicNodeBenchWithReportResponse, MetabolicNodeResponse,
    MetabolicProgramResponse, MetabolicTuningResponse, NodeStatus, NodeUpgradeResponse,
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

/// `node` with one group that runs a ready instance of the program "support".
pub fn serving_support(name: &str, status: NodeStatus) -> MetabolicNodeResponse {
    serving(
        node(name, status),
        [instance("support", InstancePhase::Ready)],
    )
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

/// The bench `id` of the node `node`, with id "id-of-`node`", that was ordered at 9:00 on
/// 2026-12-16 and is in `phase`.
pub fn bench(id: &str, node: &str, phase: BenchPhase) -> MetabolicNodeBenchResponse {
    MetabolicNodeBenchResponse {
        id: id.into(),
        node_id: format!("id-of-{node}"),
        node_name: Some(node.into()),
        requested_by: None,
        requested_at: "2026-12-16T09:00:00Z".into(),
        phase,
        refusal: None,
        reported_at: None,
        report_format: None,
    }
}

/// The bench `id` of the node `node`, as the cluster's list shows it, with a report of
/// format 1 when `reported`.
pub fn listed_bench(id: &str, node: &str, reported: bool) -> MetabolicListedNodeBenchResponse {
    let phase = if reported {
        BenchPhase::Reported
    } else {
        BenchPhase::Running
    };
    let mut bench = bench(id, node, phase);
    bench.report_format = reported.then_some(1);
    MetabolicListedNodeBenchResponse {
        bench,
        configuration: None,
    }
}

/// The bench `id` of the node `node`, reported at 9:04:10 on 2026-12-16 as `report`, in the
/// format `format`, with the node program at `release`.
pub fn reported_bench(
    id: &str,
    node: &str,
    release: &str,
    format: u32,
    report: Value,
) -> MetabolicNodeBenchWithReportResponse {
    let mut reported = bench(id, node, BenchPhase::Reported);
    reported.reported_at = Some("2026-12-16T09:04:10Z".into());
    reported.report_format = Some(format);
    MetabolicNodeBenchWithReportResponse {
        bench: reported,
        configuration: Some(BenchConfigurationResponse {
            release: Some(release.into()),
            cards: Vec::new(),
            instances: Vec::new(),
        }),
        report: Some(report),
    }
}

/// `bench` as the bench route reads it, with no configuration and no report.
pub fn unreported(bench: MetabolicNodeBenchResponse) -> MetabolicNodeBenchWithReportResponse {
    MetabolicNodeBenchWithReportResponse {
        bench,
        configuration: None,
        report: None,
    }
}

/// The tuning `id`, recorded by the node with id `tuned_by` at 9:00 on 2026-12-16 with release
/// 0.3.4, whose tunes weigh 6900 bytes, that no program of the cluster built.
pub fn tuning(id: &str, tuned_by: &str) -> MetabolicTuningResponse {
    MetabolicTuningResponse {
        id: id.into(),
        node_version: "0.3.4".into(),
        program: "5f1c9a0e7b3d2c48".into(),
        hardware: vec!["cuda_ptx-sm89_NVIDIA-GeForce-RTX-4060_par24".into()],
        described: Value::Null,
        tuned_by: tuned_by.into(),
        tuned_at: "2026-12-16T09:00:00Z".into(),
        tunes_bytes: 6900,
        built_by: Vec::new(),
        loaded_by: Vec::new(),
    }
}
