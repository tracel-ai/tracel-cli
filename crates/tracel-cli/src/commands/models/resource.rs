use tracel_client::ApiErrorCode;

use super::aliases::ListModelAliases;
use super::list::ListModels;
use super::versions::ListModelVersions;
use crate::command::Suggestion;
use crate::console::Resource;

pub fn model(name: &str) -> Resource {
    Resource {
        codes: vec![ApiErrorCode::Model],
        name: format!("model '{name}'"),
        plural: "models",
        listed_by: Suggestion::of::<ListModels>(&[]),
        within: None,
    }
}

pub fn model_version(model_name: &str, version: u32) -> Resource {
    Resource {
        codes: vec![ApiErrorCode::ModelVersion],
        name: format!("version {version}"),
        plural: "versions",
        listed_by: Suggestion::of::<ListModelVersions>(&[model_name]),
        within: Some(Box::new(model(model_name))),
    }
}

/// A version the user named by its number, `latest` or an alias.
pub fn version_or_alias(model_name: &str, reference: &str) -> Resource {
    Resource {
        codes: vec![ApiErrorCode::ModelVersion, ApiErrorCode::ModelAlias],
        name: format!("version or alias '{reference}'"),
        plural: "versions",
        listed_by: Suggestion::of::<ListModelVersions>(&[model_name]),
        within: Some(Box::new(model(model_name))),
    }
}

pub fn model_alias(model_name: &str, alias: &str) -> Resource {
    Resource {
        codes: vec![ApiErrorCode::ModelAlias],
        name: format!("alias '{alias}'"),
        plural: "aliases",
        listed_by: Suggestion::of::<ListModelAliases>(&[model_name]),
        within: Some(Box::new(model(model_name))),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::test_support::missing_hint;

    #[rstest]
    #[case::model(
        model("weights"),
        "List models with `tracel models list --project alice/demo`."
    )]
    #[case::version(
        model_version("weights", 7),
        "List versions with `tracel models versions list weights --project alice/demo`."
    )]
    #[case::version_or_alias(
        version_or_alias("weights", "production"),
        "List versions with `tracel models versions list weights --project alice/demo`."
    )]
    #[case::alias(
        model_alias("weights", "production"),
        "List aliases with `tracel models aliases list weights --project alice/demo`."
    )]
    fn given_a_missing_resource_of_a_model_when_saying_how_to_find_one_then_it_names_their_list(
        #[case] resource: Resource,
        #[case] expected: &str,
    ) {
        let hint = missing_hint(&resource);

        assert_eq!(hint, expected);
    }
}
