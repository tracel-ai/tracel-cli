use super::get::GetProgram;
use super::list::ListPrograms;
use crate::command::Group;

pub fn group() -> Group {
    Group::new(
        "programs",
        "Browse the cluster's programs and where they are placed",
    )
    .command::<ListPrograms>()
    .command::<GetProgram>()
}
