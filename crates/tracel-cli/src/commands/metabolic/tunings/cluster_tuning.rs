use serde::Serialize;
use tracel_client::console::metabolic::{
    MetabolicNodeResponse, MetabolicProgramResponse, MetabolicTuningResponse,
};

/// A tuning as the Tracel Console describes it, with the names of what in the cluster it
/// belongs to.
#[derive(Serialize)]
pub struct ClusterTuning {
    #[serde(flatten)]
    pub tuning: MetabolicTuningResponse,
    /// The programs of the cluster that loads built it for.
    pub programs: Vec<String>,
    /// The node that recorded it, unless it is not one of the cluster's.
    pub tuned_by_name: Option<String>,
    /// The nodes of the cluster whose last load of a program was built from it.
    pub loaded_on: Vec<String>,
}

impl ClusterTuning {
    /// `tuning`, with the names that `nodes` and `programs`, which are the cluster's, give.
    pub fn of(
        tuning: MetabolicTuningResponse,
        nodes: &[MetabolicNodeResponse],
        programs: &[MetabolicProgramResponse],
    ) -> Self {
        let node_name = |id: &str| {
            nodes
                .iter()
                .find(|node| node.id == id)
                .map(|node| node.name.clone())
        };
        let program_names = tuning.built_by.iter().filter_map(|id| {
            programs
                .iter()
                .find(|program| program.id == *id)
                .map(|program| program.name.clone())
        });
        let programs = unique(program_names);
        let loaded_on = unique(
            tuning
                .loaded_by
                .iter()
                .filter_map(|instance| node_name(&instance.node_id)),
        );
        Self {
            tuned_by_name: node_name(&tuning.tuned_by),
            programs,
            loaded_on,
            tuning,
        }
    }

    /// The hardware it was built on, each identity once, in the order the Tracel Console gives
    /// them.
    pub fn hardware(&self) -> Vec<&str> {
        unique(self.tuning.hardware.iter().map(String::as_str))
    }
}

/// `items` once each, in the order they first come.
fn unique<T: PartialEq>(items: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut seen: Vec<T> = Vec::new();
    for item in items {
        if !seen.contains(&item) {
            seen.push(item);
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use tracel_client::console::metabolic::{NodeStatus, TuningInstanceResponse};

    use super::*;
    use crate::commands::metabolic::sample;

    #[test]
    fn given_a_tuning_when_naming_what_it_belongs_to_then_the_names_come_from_the_cluster_and_each_is_once()
     {
        let mut tuning = sample::tuning("t-1", "id-of-gpu-1");
        tuning.built_by = vec!["id-of-support".into(), "id-of-removed".into()];
        let instance = |node: &str| TuningInstanceResponse {
            node_id: node.into(),
            instance_id: "instance".into(),
            program_id: "id-of-support".into(),
        };
        tuning.loaded_by = vec![instance("id-of-gpu-1"), instance("id-of-gpu-1")];
        let nodes = [sample::node("gpu-1", NodeStatus::Online)];
        let programs = [sample::program("support")];

        let listed = ClusterTuning::of(tuning, &nodes, &programs);

        assert_eq!(listed.programs, ["support"]);
        assert_eq!(listed.tuned_by_name.as_deref(), Some("gpu-1"));
        assert_eq!(listed.loaded_on, ["gpu-1"]);
    }

    #[test]
    fn given_a_tuning_recorded_by_a_node_of_another_cluster_when_naming_it_then_there_is_no_name() {
        let tuning = sample::tuning("t-1", "id-of-elsewhere");

        let listed = ClusterTuning::of(tuning, &[], &[]);

        assert_eq!(listed.tuned_by_name, None);
    }

    #[test]
    fn given_a_tuning_built_on_several_devices_of_one_kind_when_listing_its_hardware_then_each_identity_is_once()
     {
        let mut tuning = sample::tuning("t-1", "id-of-gpu-1");
        tuning.hardware = ["cuda_a", "hip_b", "cuda_a"].map(String::from).to_vec();

        let listed = ClusterTuning::of(tuning, &[], &[]);

        assert_eq!(listed.hardware(), ["cuda_a", "hip_b"]);
    }
}
