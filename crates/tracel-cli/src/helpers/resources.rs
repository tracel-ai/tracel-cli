use tracel_client::{ApiErrorCode, ClientError};

use crate::error::{CliError, ErrorKind};

/// What a command looked for on the Tracel Console, to name it when it is missing.
#[derive(Clone, Copy)]
pub enum Resource<'a> {
    Experiment(i32),
    Artifact { experiment: i32, artifact: &'a str },
}

impl Resource<'_> {
    /// Name the resource in a sentence, such as "artifact 'weights' of experiment 42".
    fn named(self) -> String {
        match self {
            Self::Experiment(experiment) => format!("experiment {experiment}"),
            Self::Artifact {
                experiment,
                artifact,
            } => format!("artifact '{artifact}' of experiment {experiment}"),
        }
    }
}

/// Turn the Tracel Console's "not found" for `resource` into an error that names it and
/// how to list what exists. Other errors stay as they are.
pub fn map_resource_error(
    error: ClientError,
    namespace: &str,
    project: &str,
    resource: Resource<'_>,
) -> anyhow::Error {
    let (message, hint) = match (&error, resource) {
        (ClientError::NotFoundWithCode(ApiErrorCode::ObjectStorageFile), resource) => {
            let message = format!(
                "The files of {} are missing from the Tracel Console's storage.",
                resource.named()
            );
            return CliError::new(ErrorKind::NotFound, message).into();
        }
        (
            ClientError::NotFound
            | ClientError::NotFoundWithCode(ApiErrorCode::Unknown | ApiErrorCode::Experiment),
            Resource::Experiment(experiment),
        )
        | (
            ClientError::NotFoundWithCode(ApiErrorCode::Experiment),
            Resource::Artifact { experiment, .. },
        ) => (
            format!("No experiment {experiment} in {namespace}/{project}."),
            "List experiments with `tracel experiments list`.".to_string(),
        ),
        (
            ClientError::NotFoundWithCode(ApiErrorCode::ExperimentArtifact),
            Resource::Artifact {
                experiment,
                artifact,
            },
        ) => (
            format!("No artifact '{artifact}' in experiment {experiment}."),
            format!("List artifacts with `tracel artifacts list {experiment}`."),
        ),
        _ => return error.into(),
    };
    CliError::new(ErrorKind::NotFound, message)
        .with_hint(hint)
        .into()
}

/// Find the artifact `value` names among `(id, name)` pairs: by id first, else by a
/// name only one artifact has.
pub fn select_artifact<'a>(
    items: impl IntoIterator<Item = (&'a str, &'a str)>,
    value: &str,
    experiment: i32,
) -> Result<usize, CliError> {
    let mut matches = Vec::new();
    for (index, (id, name)) in items.into_iter().enumerate() {
        if id == value {
            return Ok(index);
        }
        if name == value {
            matches.push((index, id));
        }
    }
    match matches.as_slice() {
        [] => Err(CliError::new(
            ErrorKind::NotFound,
            format!("No artifact '{value}' in experiment {experiment}."),
        )
        .with_hint(format!(
            "List artifacts with `tracel artifacts list {experiment}`."
        ))),
        [(index, _)] => Ok(*index),
        _ => Err(CliError::new(
            ErrorKind::Conflict,
            format!("Several artifacts in experiment {experiment} are named '{value}'."),
        )
        .with_hint(format!(
            "Pass one of their ids: {}.",
            matches
                .iter()
                .map(|(_, id)| *id)
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::{ErrorReport, classify};

    #[rstest]
    #[case::experiment(
        ApiErrorCode::Experiment,
        Resource::Experiment(9),
        "experiment 9",
        "tracel experiments list"
    )]
    #[case::experiment_of_an_artifact(
        ApiErrorCode::Experiment,
        Resource::Artifact { experiment: 9, artifact: "weights" },
        "experiment 9",
        "tracel experiments list"
    )]
    #[case::artifact(
        ApiErrorCode::ExperimentArtifact,
        Resource::Artifact { experiment: 9, artifact: "weights" },
        "'weights'",
        "tracel artifacts list 9"
    )]
    fn given_the_console_says_what_is_missing_when_mapping_the_error_then_it_names_it_and_how_to_list_them(
        #[case] code: ApiErrorCode,
        #[case] resource: Resource<'static>,
        #[case] named: &str,
        #[case] command: &str,
    ) {
        let error = map_resource_error(
            ClientError::NotFoundWithCode(code),
            "alice",
            "demo",
            resource,
        );

        assert!(error.to_string().contains(named), "{error}");
        assert!(ErrorReport::new(&error).hint.unwrap().contains(command));
    }

    #[test]
    fn given_a_plain_not_found_for_an_experiment_when_mapping_the_error_then_it_names_the_experiment()
     {
        let error = map_resource_error(
            ClientError::NotFound,
            "alice",
            "demo",
            Resource::Experiment(9),
        );

        assert!(error.to_string().contains("experiment 9"), "{error}");
        assert!(
            ErrorReport::new(&error)
                .hint
                .unwrap()
                .contains("tracel experiments list")
        );
    }

    #[test]
    fn given_the_stored_files_are_missing_when_mapping_the_error_then_it_says_so_of_the_resource() {
        let error = map_resource_error(
            ClientError::NotFoundWithCode(ApiErrorCode::ObjectStorageFile),
            "alice",
            "demo",
            Resource::Artifact {
                experiment: 9,
                artifact: "weights",
            },
        );

        assert_eq!(classify(&error), ErrorKind::NotFound);
        assert!(
            error
                .to_string()
                .contains("artifact 'weights' of experiment 9"),
            "{error}"
        );
    }

    #[rstest]
    #[case::unauthenticated(ClientError::Unauthenticated)]
    #[case::server_error(ClientError::InternalServerError)]
    #[case::another_resource(ClientError::NotFoundWithCode(ApiErrorCode::Dataset))]
    fn given_another_error_when_mapping_it_then_it_stays_the_client_error(
        #[case] client_error: ClientError,
    ) {
        let error = map_resource_error(client_error, "alice", "demo", Resource::Experiment(9));

        assert!(error.is::<ClientError>(), "{error:?}");
    }

    const ARTIFACTS: [(&str, &str); 3] = [("a1", "weights"), ("a2", "weights"), ("a3", "logs")];

    #[rstest]
    #[case::by_id("a2", 1)]
    #[case::by_unique_name("logs", 2)]
    fn given_an_id_or_a_unique_name_when_selecting_an_artifact_then_it_is_found(
        #[case] value: &str,
        #[case] index: usize,
    ) {
        let selected = select_artifact(ARTIFACTS, value, 7).unwrap();

        assert_eq!(selected, index);
    }

    #[test]
    fn given_a_name_several_artifacts_share_when_selecting_an_artifact_then_their_ids_are_offered()
    {
        let error = anyhow::Error::new(select_artifact(ARTIFACTS, "weights", 7).unwrap_err());

        assert_eq!(classify(&error), ErrorKind::Conflict);
        assert!(ErrorReport::new(&error).hint.unwrap().contains("a1, a2"));
    }

    #[test]
    fn given_an_unknown_artifact_when_selecting_it_then_it_is_not_found() {
        let error = select_artifact(ARTIFACTS, "missing", 7).unwrap_err();

        assert_eq!(error.kind, ErrorKind::NotFound);
    }
}
