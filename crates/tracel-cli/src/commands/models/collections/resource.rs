use tracel_client::ApiErrorCode;

use super::list::ListCollections;
use crate::command::Suggestion;
use crate::console::Resource;

/// A collection of the project's models, by the slug the Tracel Console gave it.
pub fn collection(slug: &str) -> Resource {
    Resource {
        codes: vec![ApiErrorCode::ModelCollection],
        name: format!("collection '{slug}'"),
        plural: "collections",
        listed_by: Suggestion::of::<ListCollections>(&[]),
        within: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::missing_hint;

    #[test]
    fn given_a_missing_collection_when_saying_how_to_find_one_then_it_names_the_list_of_collections()
     {
        let hint = missing_hint(&collection("qwen3.8-27b"));

        assert_eq!(
            hint,
            "List collections with `tracel models collections list --project alice/demo`."
        );
    }
}
