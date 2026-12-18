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
    /// The cards it was built on, as their makers name them.
    pub cards: Vec<String>,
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
        let cards = unique(tuning.hardware.iter().map(|card| card_name(card)));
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
            cards,
            programs,
            loaded_on,
            tuning,
        }
    }
}

/// The name of the card that the identity `hardware` is of, such as "NVIDIA GeForce RTX 4060"
/// for `cuda_ptx-sm89_NVIDIA-GeForce-RTX-4060_par24`: the third of its four parts. An identity of
/// another shape is its own name.
fn card_name(hardware: &str) -> String {
    match hardware.split('_').collect::<Vec<_>>().as_slice() {
        [_, _, card, _] => card.replace('-', " "),
        _ => hardware.to_string(),
    }
}

/// `names` once each, in the order they first come.
fn unique(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for name in names {
        if !seen.contains(&name) {
            seen.push(name);
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::metabolic::{NodeStatus, TuningInstanceResponse};

    use super::*;
    use crate::commands::metabolic::sample;

    #[rstest]
    #[case::a_cuda_card(
        "cuda_ptx-sm89_NVIDIA-GeForce-RTX-4060_par24",
        "NVIDIA GeForce RTX 4060"
    )]
    #[case::a_name_of_one_word("metal_msl_M2_par8", "M2")]
    #[case::another_shape("cpu", "cpu")]
    #[case::a_name_with_underscores(
        "cuda_ptx_NVIDIA_GeForce_par24",
        "cuda_ptx_NVIDIA_GeForce_par24"
    )]
    fn given_the_identity_of_a_card_when_naming_it_then_it_is_the_third_of_its_four_parts(
        #[case] hardware: &str,
        #[case] expected: &str,
    ) {
        let name = card_name(hardware);

        assert_eq!(name, expected);
    }

    #[test]
    fn given_a_tuning_when_naming_what_it_belongs_to_then_the_names_come_from_the_cluster_and_each_is_once()
     {
        let mut tuning = sample::tuning("t-1", "id-of-gpu-1");
        tuning.hardware = vec![
            "cuda_ptx-sm89_NVIDIA-GeForce-RTX-4060_par24".into(),
            "cuda_ptx-sm89_NVIDIA-GeForce-RTX-4060_par24".into(),
        ];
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

        assert_eq!(listed.cards, ["NVIDIA GeForce RTX 4060"]);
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
}
