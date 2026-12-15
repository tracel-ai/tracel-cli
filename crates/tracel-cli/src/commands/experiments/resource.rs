use tracel_client::ApiErrorCode;

use crate::console::Resource;

pub fn experiment(num: i32) -> Resource {
    Resource {
        codes: vec![ApiErrorCode::Experiment],
        name: format!("experiment {num}"),
        plural: "experiments",
        listed_by: ["experiments", "list"].map(String::from).into(),
        within: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::parse;

    #[test]
    fn given_an_experiment_when_its_error_says_how_to_list_them_then_tracel_has_that_command() {
        let listed = parse(&experiment(3).list_command());

        assert!(listed.is_ok(), "{:?}", listed.err());
    }
}
