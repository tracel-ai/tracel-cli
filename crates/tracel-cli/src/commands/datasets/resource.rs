use tracel_client::ApiErrorCode;

use super::list::ListDatasets;
use crate::command::Suggestion;
use crate::console::Resource;

pub fn dataset(name: &str) -> Resource {
    Resource {
        codes: vec![ApiErrorCode::Dataset],
        name: format!("dataset '{name}'"),
        plural: "datasets",
        listed_by: Suggestion::of::<ListDatasets>(&[]),
        within: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::missing_hint;

    #[test]
    fn given_a_missing_dataset_when_saying_how_to_find_one_then_it_names_the_list_of_datasets() {
        let hint = missing_hint(&dataset("images"));

        assert_eq!(
            hint,
            "List datasets with `tracel datasets list --project alice/demo`."
        );
    }
}
