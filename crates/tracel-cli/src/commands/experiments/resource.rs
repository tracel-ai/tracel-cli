use tracel_client::ApiErrorCode;

use super::list::ListExperiments;
use crate::command::Suggestion;
use crate::console::Resource;

pub fn experiment(num: i32) -> Resource {
    Resource {
        codes: vec![ApiErrorCode::Experiment],
        name: format!("experiment {num}"),
        plural: "experiments",
        listed_by: Suggestion::of::<ListExperiments>(&[]),
        within: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::missing_hint;

    #[test]
    fn given_a_missing_experiment_when_saying_how_to_find_one_then_it_names_the_list_of_experiments()
     {
        let hint = missing_hint(&experiment(3));

        assert_eq!(
            hint,
            "List experiments with `tracel experiments list --project alice/demo`."
        );
    }
}
