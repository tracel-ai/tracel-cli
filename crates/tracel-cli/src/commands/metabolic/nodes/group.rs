use super::add::AddNode;
use super::get::GetNode;
use super::list::ListNodes;
use super::rename::RenameNode;
use super::revoke::RevokeNode;
use super::upgrade::UpgradeNode;
use super::wait::WaitForNode;
use crate::command::Group;

pub fn group() -> Group {
    Group::new(
        "nodes",
        "Manage the cluster's nodes, their cards and what they serve",
    )
    .command::<ListNodes>()
    .command::<GetNode>()
    .command::<AddNode>()
    .command::<WaitForNode>()
    .command::<RenameNode>()
    .command::<UpgradeNode>()
    .command::<RevokeNode>()
}
