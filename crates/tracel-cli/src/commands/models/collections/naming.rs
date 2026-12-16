//! Why the Tracel Console refuses a name for a collection.

use tracel_client::{ApiErrorCode, ClientError};

use super::list::ListCollections;
use crate::command::Project;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};

/// Explain why the Tracel Console refused `name` for a collection of `project`, when the
/// refusal is about the name. Any other error stays as it is.
pub fn explain_refusal(
    error: anyhow::Error,
    project: &Project,
    name: &str,
    context: &CliContext,
) -> anyhow::Error {
    let refusal = error
        .downcast_ref::<ClientError>()
        .and_then(|refused| name_refusal(refused, project, name, context));
    refusal.map_or(error, anyhow::Error::from)
}

/// The refusal of a name: another collection of the project has the slug it gives, or it
/// gives no valid slug. None for any other error.
fn name_refusal(
    error: &ClientError,
    project: &Project,
    name: &str,
    context: &CliContext,
) -> Option<CliError> {
    let ClientError::ApiError { body, .. } = error else {
        return None;
    };
    match body.code {
        ApiErrorCode::ModelCollectionConflict => Some(slug_taken(project, name, context)),
        ApiErrorCode::InvalidModelCollectionName => Some(slug_invalid(name, &body.message)),
        _ => None,
    }
}

fn slug_taken(project: &Project, name: &str, context: &CliContext) -> CliError {
    let list = context.command::<ListCollections>(&[]);
    CliError::new(
        ErrorKind::Conflict,
        format!("Another collection in {project} already has the slug that '{name}' gives."),
    )
    .with_hint(format!(
        "Choose another name. List collections with `{list}`."
    ))
}

fn slug_invalid(name: &str, reason: &str) -> CliError {
    CliError::new(
        ErrorKind::Usage,
        format!("Can't name a collection '{name}': {reason}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{ErrorReport, classify};
    use crate::test_support::{api_error, context};
    use crate::workspace::ProjectSource;

    fn demo() -> Project {
        Project {
            namespace: "alice".into(),
            name: "demo".into(),
            source: ProjectSource::Flag,
        }
    }

    #[test]
    fn given_a_name_whose_slug_is_taken_when_explaining_the_refusal_then_it_is_a_conflict_that_says_how_to_list_them()
     {
        let refused = api_error(409, ApiErrorCode::ModelCollectionConflict).into();
        let context = context(&["--project", "alice/demo", "--dev"]);

        let error = explain_refusal(refused, &demo(), "Qwen3.8 27B", &context);

        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::Conflict);
        assert!(
            report.message.contains("'Qwen3.8 27B'"),
            "{}",
            report.message
        );
        assert!(
            report
                .hint
                .unwrap()
                .contains("`tracel models collections list --project alice/demo --dev`")
        );
    }

    #[test]
    fn given_a_name_that_gives_no_slug_when_explaining_the_refusal_then_it_is_a_usage_error_with_the_reason()
     {
        let refused = api_error(400, ApiErrorCode::InvalidModelCollectionName).into();
        let context = context(&["--project", "alice/demo"]);

        let error = explain_refusal(refused, &demo(), "!!!", &context);

        assert_eq!(classify(&error), ErrorKind::Usage);
        let message = ErrorReport::new(&error).message;
        assert!(message.contains("'!!!'"), "{message}");
        assert!(message.contains("from the server"), "{message}");
    }

    #[test]
    fn given_another_refusal_when_explaining_it_then_the_error_stays() {
        let refused = api_error(403, ApiErrorCode::Unknown).into();
        let context = context(&["--project", "alice/demo"]);

        let error = explain_refusal(refused, &demo(), "Qwen", &context);

        assert!(error.is::<ClientError>(), "{error:?}");
    }
}
