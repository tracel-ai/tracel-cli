use tracel_client::ApiErrorCode;

use super::list::ListArtifacts;
use crate::command::Suggestion;
use crate::commands::experiments::experiment;
use crate::console::Resource;

pub fn artifact(experiment_num: i32, name: &str) -> Resource {
    Resource {
        codes: vec![ApiErrorCode::ExperimentArtifact],
        name: format!("artifact '{name}'"),
        plural: "artifacts",
        listed_by: Suggestion::of::<ListArtifacts>(&[&experiment_num.to_string()]),
        within: Some(Box::new(experiment(experiment_num))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::missing_hint;

    #[test]
    fn given_a_missing_artifact_when_saying_how_to_find_one_then_it_names_the_list_of_its_experiment()
     {
        let hint = missing_hint(&artifact(3, "weights"));

        assert_eq!(
            hint,
            "List artifacts with `tracel experiments artifacts list 3 --project alice/demo`."
        );
    }
}
