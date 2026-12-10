use super::get::GetDataset;
use super::list::ListDatasets;
use super::versions::ListDatasetVersions;
use crate::command::Group;

pub fn group() -> Group {
    Group::new("datasets", "Browse the project's datasets")
        .command::<ListDatasets>()
        .command::<GetDataset>()
        .command::<ListDatasetVersions>()
}
