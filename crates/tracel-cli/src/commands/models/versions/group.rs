use super::get::GetModelVersion;
use super::list::ListModelVersions;
use crate::command::Group;

pub fn group() -> Group {
    Group::new("versions", "List a model's versions, or show one")
        .command::<ListModelVersions>()
        .command::<GetModelVersion>()
}
