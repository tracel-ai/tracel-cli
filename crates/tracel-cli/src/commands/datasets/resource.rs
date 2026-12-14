use tracel_client::ApiErrorCode;

use crate::console::Resource;

pub fn dataset(name: &str) -> Resource {
    Resource::new(
        ApiErrorCode::Dataset,
        format!("dataset '{name}'"),
        "datasets",
        ["datasets", "list"],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::parse;

    #[test]
    fn given_a_dataset_when_its_error_says_how_to_list_them_then_tracel_has_that_command() {
        let listed = parse(&dataset("images").listed_by());

        assert!(listed.is_ok(), "{:?}", listed.err());
    }
}
