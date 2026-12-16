use tracel_client::{ApiErrorCode, ClientError};

use super::list::ListNodes;
use crate::command::Project;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};

/// Explain why the Tracel Console refused the name `name` for a node, when the refusal is
/// about the name. Any other error stays as it is.
pub fn explain_refusal(
    error: anyhow::Error,
    name: &str,
    project: &Project,
    context: &CliContext,
) -> anyhow::Error {
    let refusal = match error.downcast_ref::<ClientError>() {
        Some(ClientError::ApiError { body, .. })
            if matches!(body.code, ApiErrorCode::MetabolicNodeNameTaken) =>
        {
            Some(
                CliError::new(
                    ErrorKind::Conflict,
                    format!("{project} already has a node named '{name}'."),
                )
                .with_hint(format!(
                    "Pick another name. List the nodes with `{}`.",
                    context.command::<ListNodes>(&[])
                )),
            )
        }
        Some(ClientError::ApiError { body, .. })
            if matches!(body.code, ApiErrorCode::InvalidMetabolicNodeName) =>
        {
            Some(CliError::new(
                ErrorKind::Usage,
                format!("Can't name a node '{name}': {}", body.message),
            ))
        }
        _ => None,
    };
    refusal.map_or(error, anyhow::Error::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{ErrorReport, classify};
    use crate::test_support::{api_error, context};
    use crate::workspace::ProjectSource;

    fn acme_chat() -> Project {
        Project {
            namespace: "acme".into(),
            name: "chat".into(),
            source: ProjectSource::Flag,
        }
    }

    #[test]
    fn given_a_node_that_exists_when_the_console_refuses_its_name_then_it_conflicts_and_the_hint_lists_the_nodes()
     {
        let refusal = anyhow::Error::new(api_error(409, ApiErrorCode::MetabolicNodeNameTaken));

        let error = explain_refusal(refusal, "gpu-1", &acme_chat(), &context(&[]));

        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::Conflict);
        assert!(report.message.contains("gpu-1"), "{}", report.message);
        assert!(report.hint.unwrap().contains("nodes list"));
    }

    #[test]
    fn given_a_name_the_console_does_not_take_when_it_refuses_it_then_it_is_a_usage_error() {
        let refusal = anyhow::Error::new(api_error(400, ApiErrorCode::InvalidMetabolicNodeName));

        let error = explain_refusal(refusal, "gpu 1", &acme_chat(), &context(&[]));

        assert_eq!(classify(&error), ErrorKind::Usage);
    }

    #[test]
    fn given_another_refusal_when_adding_a_node_then_it_is_left_as_it_is() {
        let refusal = anyhow::Error::new(api_error(403, ApiErrorCode::LimitReached));

        let error = explain_refusal(refusal, "gpu-1", &acme_chat(), &context(&[]));

        assert_eq!(classify(&error), ErrorKind::LimitReached);
    }
}
