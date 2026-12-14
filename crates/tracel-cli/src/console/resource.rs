use std::mem::discriminant;

use tracel_client::{ApiErrorCode, ClientError};

use crate::command::Project;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};

/// Something a project holds on the Tracel Console, with what an error says when it is
/// missing. One that belongs to another, such as a version of a model, is [`within`] it.
///
/// [`within`]: Resource::within
pub struct Resource {
    codes: Vec<ApiErrorCode>,
    name: String,
    plural: &'static str,
    listed_by: Vec<String>,
    within: Option<Box<Resource>>,
}

impl Resource {
    /// A resource that the Tracel Console says it doesn't have with `code`. `name` is how a
    /// sentence names it, such as "dataset 'images'", `plural` what several are called, and
    /// `listed_by` the arguments of the `tracel` command that lists them.
    pub fn new<S: Into<String>>(
        code: ApiErrorCode,
        name: impl Into<String>,
        plural: &'static str,
        listed_by: impl IntoIterator<Item = S>,
    ) -> Self {
        Self {
            codes: vec![code],
            name: name.into(),
            plural,
            listed_by: listed_by.into_iter().map(Into::into).collect(),
            within: None,
        }
    }

    /// The Tracel Console says it doesn't have it with `code` too, such as a version that
    /// the user named by an alias.
    pub fn or(mut self, code: ApiErrorCode) -> Self {
        self.codes.push(code);
        self
    }

    /// It belongs to `parent`, so the Tracel Console may say it is `parent` that it
    /// doesn't have.
    pub fn within(mut self, parent: Resource) -> Self {
        self.within = Some(Box::new(parent));
        self
    }

    /// The arguments of the `tracel` command that lists what this is one of.
    pub fn listed_by(&self) -> Vec<&str> {
        self.listed_by.iter().map(String::as_str).collect()
    }

    /// The one the Tracel Console says it doesn't have in `error`: this, or what it is
    /// within.
    pub fn missing_in(&self, error: &ClientError) -> Option<&Resource> {
        let ClientError::NotFoundWithCode(code) = error else {
            return None;
        };
        if self
            .codes
            .iter()
            .any(|own| discriminant(own) == discriminant(code))
        {
            return Some(self);
        }
        self.within
            .as_deref()
            .and_then(|parent| parent.missing_in(error))
    }

    /// Build the error for a `project` that doesn't have this.
    pub fn missing_from(&self, project: &Project, context: &CliContext) -> CliError {
        let list = context.command(&self.listed_by());
        CliError::new(
            ErrorKind::NotFound,
            format!("No {} in {project}.", self.full_name()),
        )
        .with_hint(format!("List {} with `{list}`.", self.plural))
    }

    /// Build the error for the files the Tracel Console stores for this, and doesn't have.
    pub fn files_missing(&self) -> CliError {
        CliError::new(
            ErrorKind::NotFound,
            format!(
                "The files of {} are missing from the Tracel Console's storage.",
                self.full_name()
            ),
        )
    }

    /// Its name, then what it is within, such as "alias 'prod' of model 'weights'".
    fn full_name(&self) -> String {
        match &self.within {
            Some(parent) => format!("{} of {}", self.name, parent.full_name()),
            None => self.name.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::ErrorReport;
    use crate::helpers::ProjectSource;
    use crate::test_support::context;

    fn weights() -> Resource {
        Resource::new(
            ApiErrorCode::Model,
            "model 'weights'",
            "models",
            ["models", "list"],
        )
    }

    fn production() -> Resource {
        Resource::new(
            ApiErrorCode::ModelAlias,
            "alias 'production'",
            "aliases",
            ["models", "alias", "list", "weights"],
        )
        .within(weights())
    }

    fn demo() -> Project {
        Project {
            namespace: "alice".into(),
            name: "demo".into(),
            source: ProjectSource::Flag,
        }
    }

    #[rstest]
    #[case::itself(ApiErrorCode::ModelAlias, Some("alias 'production'"))]
    #[case::what_it_is_within(ApiErrorCode::Model, Some("model 'weights'"))]
    #[case::something_else(ApiErrorCode::Dataset, None)]
    fn given_an_answer_naming_a_resource_when_looking_for_what_is_missing_then_it_is_that_level(
        #[case] code: ApiErrorCode,
        #[case] missing: Option<&str>,
    ) {
        let production = production();

        let level = production.missing_in(&ClientError::NotFoundWithCode(code));

        assert_eq!(level.map(|level| level.name.as_str()), missing);
    }

    #[rstest]
    #[case::not_found(ClientError::NotFound)]
    #[case::unknown(ClientError::NotFoundWithCode(ApiErrorCode::Unknown))]
    #[case::unauthenticated(ClientError::Unauthenticated)]
    fn given_an_answer_naming_nothing_when_looking_for_what_is_missing_then_nothing_is(
        #[case] answer: ClientError,
    ) {
        let production = production();

        let missing = production.missing_in(&answer);

        assert!(missing.is_none());
    }

    #[test]
    fn given_a_resource_that_also_has_another_code_when_looking_for_what_is_missing_then_either_names_it()
     {
        let version = Resource::new(
            ApiErrorCode::ModelVersion,
            "version or alias 'production'",
            "versions",
            ["models", "versions", "weights"],
        )
        .or(ApiErrorCode::ModelAlias);

        let named_by_alias =
            version.missing_in(&ClientError::NotFoundWithCode(ApiErrorCode::ModelAlias));

        assert!(named_by_alias.is_some());
    }

    #[test]
    fn given_a_resource_within_another_when_it_is_missing_then_the_error_names_both_and_how_to_list_it()
     {
        let context = context(&["--project", "alice/demo"]);

        let error = anyhow::Error::new(production().missing_from(&demo(), &context));

        let report = ErrorReport::new(&error);
        assert_eq!(
            report.message,
            "No alias 'production' of model 'weights' in alice/demo."
        );
        assert_eq!(
            report.hint,
            Some("List aliases with `tracel models alias list weights --project alice/demo`.")
        );
    }

    #[test]
    fn given_a_resource_within_another_when_its_files_are_missing_then_the_error_names_both() {
        let error = anyhow::Error::new(production().files_missing());

        assert_eq!(
            ErrorReport::new(&error).message,
            "The files of alias 'production' of model 'weights' are missing from the Tracel Console's storage."
        );
    }
}
