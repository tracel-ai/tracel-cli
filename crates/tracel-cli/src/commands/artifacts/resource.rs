use tracel_client::ApiErrorCode;

use crate::commands::experiments::experiment;
use crate::console::Resource;

pub fn artifact(experiment_num: i32, name: &str) -> Resource {
    Resource {
        codes: vec![ApiErrorCode::ExperimentArtifact],
        name: format!("artifact '{name}'"),
        plural: "artifacts",
        listed_by: ["artifacts", "list", &experiment_num.to_string()]
            .map(String::from)
            .into(),
        within: Some(Box::new(experiment(experiment_num))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::parse;

    #[test]
    fn given_an_artifact_when_its_error_says_how_to_list_them_then_tracel_has_that_command() {
        let listed = parse(&artifact(3, "weights").list_command());

        assert!(listed.is_ok(), "{:?}", listed.err());
    }
}
