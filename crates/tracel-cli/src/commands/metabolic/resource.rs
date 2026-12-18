use tracel_client::ApiErrorCode;

use super::benches::ListBenches;
use super::keys::ListKeys;
use super::nodes::ListNodes;
use super::programs::ListPrograms;
use super::tunings::ListTunings;
use crate::command::Suggestion;
use crate::console::Resource;

pub fn node(value: &str) -> Resource {
    Resource {
        codes: Vec::new(),
        name: format!("node '{value}'"),
        plural: "nodes",
        listed_by: Suggestion::of::<ListNodes>(&[]),
        within: None,
    }
}

pub fn program(value: &str) -> Resource {
    Resource {
        codes: Vec::new(),
        name: format!("program '{value}'"),
        plural: "programs",
        listed_by: Suggestion::of::<ListPrograms>(&[]),
        within: None,
    }
}

pub fn key(value: &str) -> Resource {
    Resource {
        codes: Vec::new(),
        name: format!("key '{value}'"),
        plural: "keys",
        listed_by: Suggestion::of::<ListKeys>(&[]),
        within: None,
    }
}

pub fn bench(value: &str) -> Resource {
    Resource {
        codes: vec![ApiErrorCode::MetabolicNodeBench],
        name: format!("bench '{value}'"),
        plural: "benches",
        listed_by: Suggestion::of::<ListBenches>(&[]),
        within: None,
    }
}

pub fn tuning(value: &str) -> Resource {
    Resource {
        codes: vec![ApiErrorCode::MetabolicTunedProgram],
        name: format!("tuning '{value}'"),
        plural: "tunings",
        listed_by: Suggestion::of::<ListTunings>(&[]),
        within: None,
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::test_support::missing_hint;

    #[rstest]
    #[case::node(
        node("gpu-1"),
        "List nodes with `tracel metabolic nodes list --project alice/demo`."
    )]
    #[case::program(
        program("support"),
        "List programs with `tracel metabolic programs list --project alice/demo`."
    )]
    #[case::key(
        key("support-bot"),
        "List keys with `tracel metabolic keys list --project alice/demo`."
    )]
    #[case::bench(
        bench("bench-1"),
        "List benches with `tracel metabolic benches list --project alice/demo`."
    )]
    #[case::tuning(
        tuning("3fdc6027-7740-4b82-9e80-b39caf8b3aaa"),
        "List tunings with `tracel metabolic tunings list --project alice/demo`."
    )]
    fn given_a_missing_resource_of_the_cluster_when_saying_how_to_find_one_then_it_names_their_list(
        #[case] resource: Resource,
        #[case] expected: &str,
    ) {
        let hint = missing_hint(&resource);

        assert_eq!(hint, expected);
    }
}
