use tracel_client::console::metabolic::{MetabolicNodeResponse, NodeStatus};

use crate::error::{CliError, ErrorKind};

/// Fail for a node that was revoked, which keeps no name to change.
pub fn refuse_revoked(node: &MetabolicNodeResponse) -> Result<(), CliError> {
    match node.status {
        NodeStatus::Revoked => Err(CliError::new(
            ErrorKind::Conflict,
            format!("Node '{}' was revoked.", node.name),
        )),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::commands::metabolic::sample::node;

    #[rstest]
    #[case::revoked(NodeStatus::Revoked, false)]
    #[case::online(NodeStatus::Online, true)]
    #[case::offline(NodeStatus::Offline, true)]
    #[case::not_connected_yet(NodeStatus::Enrolled, true)]
    fn given_a_node_when_asking_whether_it_can_change_then_only_a_revoked_one_cannot(
        #[case] status: NodeStatus,
        #[case] allowed: bool,
    ) {
        let node = node("gpu-1", status);

        let checked = refuse_revoked(&node);

        assert_eq!(checked.is_ok(), allowed);
    }
}
