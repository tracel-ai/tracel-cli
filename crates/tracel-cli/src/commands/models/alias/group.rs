use super::list::ListModelAliases;
use super::remove::RemoveModelAlias;
use super::set::SetModelAlias;
use crate::command::Group;

pub fn group() -> Group {
    Group::new("alias", "List, set or remove model aliases")
        .command::<ListModelAliases>()
        .command::<SetModelAlias>()
        .command::<RemoveModelAlias>()
}
