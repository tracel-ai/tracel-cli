use super::compare::CompareBenches;
use super::create::CreateBench;
use super::get::GetBench;
use super::list::ListBenches;
use super::wait::WaitForBench;
use crate::command::Group;

pub fn group() -> Group {
    Group::new(
        "benches",
        "Measure what the cluster's nodes serve and compare the reports",
    )
    .command::<ListBenches>()
    .command::<GetBench>()
    .command::<CreateBench>()
    .command::<WaitForBench>()
    .command::<CompareBenches>()
}
