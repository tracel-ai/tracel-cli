use super::list::ListDatasetVersions;
use crate::command::Group;

pub fn group() -> Group {
    Group::new("versions", "List a dataset's published versions").command::<ListDatasetVersions>()
}
