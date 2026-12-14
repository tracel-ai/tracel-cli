use tracel_client::ApiErrorCode;

use crate::console::Resource;

pub fn model(name: &str) -> Resource {
    Resource {
        codes: vec![ApiErrorCode::Model],
        name: format!("model '{name}'"),
        plural: "models",
        listed_by: ["models", "list"].map(String::from).into(),
        within: None,
    }
}

pub fn model_version(model_name: &str, version: u32) -> Resource {
    Resource {
        codes: vec![ApiErrorCode::ModelVersion],
        name: format!("version {version}"),
        plural: "versions",
        listed_by: ["models", "versions", model_name].map(String::from).into(),
        within: Some(Box::new(model(model_name))),
    }
}

/// A version the user named by its number, `latest` or an alias.
pub fn version_or_alias(model_name: &str, reference: &str) -> Resource {
    Resource {
        codes: vec![ApiErrorCode::ModelVersion, ApiErrorCode::ModelAlias],
        name: format!("version or alias '{reference}'"),
        plural: "versions",
        listed_by: ["models", "versions", model_name].map(String::from).into(),
        within: Some(Box::new(model(model_name))),
    }
}

pub fn model_alias(model_name: &str, alias: &str) -> Resource {
    Resource {
        codes: vec![ApiErrorCode::ModelAlias],
        name: format!("alias '{alias}'"),
        plural: "aliases",
        listed_by: ["models", "alias", "list", model_name]
            .map(String::from)
            .into(),
        within: Some(Box::new(model(model_name))),
    }
}

/// The experiment a model version is promoted from.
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
    use rstest::rstest;

    use super::*;
    use crate::test_support::parse;

    #[rstest]
    #[case::model(model("weights"))]
    #[case::version(model_version("weights", 7))]
    #[case::version_or_alias(version_or_alias("weights", "production"))]
    #[case::alias(model_alias("weights", "production"))]
    #[case::experiment(experiment(9))]
    fn given_a_resource_when_its_error_says_how_to_list_them_then_tracel_has_that_command(
        #[case] resource: Resource,
    ) {
        let listed = parse(&resource.list_command());

        assert!(listed.is_ok(), "{:?}", listed.err());
    }
}
