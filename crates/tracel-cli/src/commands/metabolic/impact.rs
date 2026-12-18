//! What stopping a node from taking requests does to what it serves.

use tracel_client::console::metabolic::MetabolicNodeResponse;

use super::placement::Placed;
use super::wording::stops_text;

/// What a change that stops a node from taking requests does to what it serves.
#[derive(Debug, PartialEq, Eq)]
pub enum Impact {
    /// It serves nothing.
    Nothing,
    /// It answers requests that other nodes could answer.
    Replies,
    /// Programs that no other node serves stop serving, as this says.
    Stops(String),
}

impl Impact {
    /// What stopping `node` from taking requests does, as `nodes` place their programs.
    pub fn of(node: &MetabolicNodeResponse, nodes: &[MetabolicNodeResponse]) -> Self {
        if !Placed::all(nodes).any(|placed| placed.uses(&node.id) && placed.serves()) {
            return Self::Nothing;
        }
        match stops_text(&node.name, &Placed::stopping_with(node, nodes)) {
            Some(stops) => Self::Stops(stops),
            None => Self::Replies,
        }
    }

    /// Whether anything that answers requests stops answering them.
    pub fn disrupts(&self) -> bool {
        !matches!(self, Self::Nothing)
    }

    /// The programs that stop serving, in a sentence, when there are some.
    pub fn stops(&self) -> Option<&str> {
        match self {
            Self::Stops(stops) => Some(stops),
            Self::Nothing | Self::Replies => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::metabolic::{InstancePhase, NodeStatus};

    use super::*;
    use crate::commands::metabolic::sample::{borrowing, instance, node, serving, serving_support};

    #[rstest]
    #[case::nothing_placed(vec![node("gpu-1", NodeStatus::Online)], Impact::Nothing)]
    #[case::still_loading(
        vec![serving(node("gpu-1", NodeStatus::Online), [instance("support", InstancePhase::LoadingWeights)])],
        Impact::Nothing
    )]
    #[case::served_elsewhere_too(
        vec![serving_support("gpu-1", NodeStatus::Online), serving_support("gpu-2", NodeStatus::Online)],
        Impact::Replies
    )]
    #[case::lends_a_card_to_a_program_served_nowhere_else(
        vec![
            node("gpu-1", NodeStatus::Online),
            borrowing(serving_support("gpu-2", NodeStatus::Online), "gpu-1"),
        ],
        Impact::Stops("support runs only on gpu-1, so it will stop serving.".into())
    )]
    #[case::served_only_here(
        vec![serving_support("gpu-1", NodeStatus::Online), node("gpu-2", NodeStatus::Online)],
        Impact::Stops("support runs only on gpu-1, so it will stop serving.".into())
    )]
    fn given_a_cluster_when_stopping_its_first_node_then_it_is_told_what_it_interrupts(
        #[case] nodes: Vec<MetabolicNodeResponse>,
        #[case] expected: Impact,
    ) {
        let impact = Impact::of(&nodes[0], &nodes);

        assert_eq!(impact, expected);
    }

    #[rstest]
    #[case::nothing(Impact::Nothing, false, None)]
    #[case::replies(Impact::Replies, true, None)]
    #[case::stops(Impact::Stops("support will stop.".into()), true, Some("support will stop."))]
    fn given_an_impact_when_asking_what_it_disrupts_then_only_nothing_disrupts_nothing_and_only_stops_name_programs(
        #[case] impact: Impact,
        #[case] disrupts: bool,
        #[case] stops: Option<&str>,
    ) {
        assert_eq!((impact.disrupts(), impact.stops()), (disrupts, stops));
    }
}
