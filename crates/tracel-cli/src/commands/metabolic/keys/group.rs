use super::create::CreateKey;
use super::list::ListKeys;
use super::revoke::RevokeKey;
use crate::command::Group;

pub fn group() -> Group {
    Group::new(
        "keys",
        "Manage the keys that let clients call the cluster's models",
    )
    .command::<ListKeys>()
    .command::<CreateKey>()
    .command::<RevokeKey>()
}
