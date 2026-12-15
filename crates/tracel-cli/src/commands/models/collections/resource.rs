use tracel_client::ApiErrorCode;

use crate::console::Resource;

/// A collection of the project's models, by the slug the Tracel Console gave it.
pub fn collection(slug: &str) -> Resource {
    Resource {
        codes: vec![ApiErrorCode::ModelCollection],
        name: format!("collection '{slug}'"),
        plural: "collections",
        listed_by: ["models", "collections", "list"].map(String::from).into(),
        within: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::parse;

    #[test]
    fn given_a_collection_when_its_error_says_how_to_list_them_then_tracel_has_that_command() {
        let listed = parse(&collection("qwen3.8-27b").list_command());

        assert!(listed.is_ok(), "{:?}", listed.err());
    }
}
