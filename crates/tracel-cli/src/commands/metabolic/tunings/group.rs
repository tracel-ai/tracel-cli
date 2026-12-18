use super::delete::DeleteTuning;
use super::list::ListTunings;
use super::pull::PullTuning;
use crate::command::Group;

pub fn group() -> Group {
    Group::new(
        "tunings",
        "Manage what the cluster's programs learned about their cards, so their next load starts faster",
    )
    .command::<ListTunings>()
    .command::<PullTuning>()
    .command::<DeleteTuning>()
}
