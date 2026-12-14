use tracel_client::ApiErrorCode;

use crate::console::Resource;

pub fn model(name: &str) -> Resource {
    Resource::new(
        ApiErrorCode::Model,
        format!("model '{name}'"),
        "models",
        ["models", "list"],
    )
}

pub fn model_version(model_name: &str, version: u32) -> Resource {
    Resource::new(
        ApiErrorCode::ModelVersion,
        format!("version {version}"),
        "versions",
        ["models", "versions", model_name],
    )
    .within(model(model_name))
}

/// A version the user named by its number, `latest` or an alias.
pub fn version_or_alias(model_name: &str, reference: &str) -> Resource {
    Resource::new(
        ApiErrorCode::ModelVersion,
        format!("version or alias '{reference}'"),
        "versions",
        ["models", "versions", model_name],
    )
    .or(ApiErrorCode::ModelAlias)
    .within(model(model_name))
}

pub fn model_alias(model_name: &str, alias: &str) -> Resource {
    Resource::new(
        ApiErrorCode::ModelAlias,
        format!("alias '{alias}'"),
        "aliases",
        ["models", "alias", "list", model_name],
    )
    .within(model(model_name))
}

/// The experiment a model version is promoted from.
pub fn experiment(num: i32) -> Resource {
    Resource::new(
        ApiErrorCode::Experiment,
        format!("experiment {num}"),
        "experiments",
        ["experiments", "list"],
    )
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
        let listed = parse(&resource.listed_by());

        assert!(listed.is_ok(), "{:?}", listed.err());
    }
}
