use super::delete::DeleteModelAlias;
use super::list::ListModelAliases;
use super::set::SetModelAlias;
use crate::command::Group;

pub fn group() -> Group {
    Group::new("aliases", "List, set or delete a model's aliases")
        .command::<ListModelAliases>()
        .command::<SetModelAlias>()
        .command::<DeleteModelAlias>()
}
