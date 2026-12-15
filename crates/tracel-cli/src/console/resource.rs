use std::mem::discriminant;

use tracel_client::{ApiErrorCode, ClientError};

use crate::command::Project;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};

/// Something a project holds on the Tracel Console, with what an error says when it is
/// missing.
pub struct Resource {
    /// What the Tracel Console says it doesn't have it with. A resource the user can name in
    /// two ways, such as a version by its number or by an alias, has a code for each.
    pub codes: Vec<ApiErrorCode>,
    /// How a sentence names it, such as "dataset 'images'".
    pub name: String,
    /// What several are called.
    pub plural: &'static str,
    /// The arguments of the `tracel` command that lists them.
    pub listed_by: Vec<String>,
    /// What it belongs to, such as the model of a version: the Tracel Console may say it
    /// doesn't have that instead.
    pub within: Option<Box<Resource>>,
}

impl Resource {
    /// The arguments of the `tracel` command that lists what this is one of.
    pub fn list_command(&self) -> Vec<&str> {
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
        let list = context.command(&self.list_command());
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
    use crate::test_support::context;
    use crate::workspace::ProjectSource;

    fn weights() -> Resource {
        Resource {
            codes: vec![ApiErrorCode::Model],
            name: "model 'weights'".into(),
            plural: "models",
            listed_by: ["models", "list"].map(String::from).into(),
            within: None,
        }
    }

    fn production() -> Resource {
        Resource {
            codes: vec![ApiErrorCode::ModelAlias],
            name: "alias 'production'".into(),
            plural: "aliases",
            listed_by: ["models", "alias", "list", "weights"]
                .map(String::from)
                .into(),
            within: Some(Box::new(weights())),
        }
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

    #[rstest]
    #[case::its_first_code(ApiErrorCode::ModelVersion)]
    #[case::its_other_code(ApiErrorCode::ModelAlias)]
    fn given_a_resource_that_has_two_codes_when_looking_for_what_is_missing_then_each_names_it(
        #[case] code: ApiErrorCode,
    ) {
        let version = Resource {
            codes: vec![ApiErrorCode::ModelVersion, ApiErrorCode::ModelAlias],
            name: "version or alias 'production'".into(),
            plural: "versions",
            listed_by: ["models", "versions", "weights"].map(String::from).into(),
            within: Some(Box::new(weights())),
        };

        let missing = version.missing_in(&ClientError::NotFoundWithCode(code));

        assert_eq!(
            missing.map(|level| level.name.as_str()),
            Some("version or alias 'production'")
        );
    }

    #[test]
    fn given_a_resource_within_another_when_it_is_missing_then_the_error_names_both_and_how_to_list_it()
     {
        let context = context(&["--project", "alice/demo"]);

        let error = anyhow::Error::new(production().missing_from(&demo(), &context));

        let report = ErrorReport::new(&error);
        assert_eq!(crate::error::classify(&error), ErrorKind::NotFound);
        assert!(
            report.message.contains("alias 'production'"),
            "{}",
            report.message
        );
        assert!(
            report.message.contains("model 'weights'"),
            "{}",
            report.message
        );
        assert!(
            report
                .hint
                .unwrap()
                .contains("`tracel models alias list weights --project alice/demo`"),
        );
    }

    #[test]
    fn given_a_resource_within_another_when_its_files_are_missing_then_the_error_names_both() {
        let error = anyhow::Error::new(production().files_missing());

        let report = ErrorReport::new(&error);
        assert_eq!(crate::error::classify(&error), ErrorKind::NotFound);
        assert!(
            report.message.contains("alias 'production'"),
            "{}",
            report.message
        );
        assert!(
            report.message.contains("model 'weights'"),
            "{}",
            report.message
        );
    }
}
