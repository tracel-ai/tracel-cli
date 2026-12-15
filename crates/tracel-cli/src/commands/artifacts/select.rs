use tracel_client::console::artifact::response::ArtifactResponse;

use super::resource::artifact;
use crate::commands::experiments::experiment;
use crate::console::ProjectConsole;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};

/// Find the artifact of experiment `experiment_num` that `value` names, by its id or by a
/// name only one artifact has.
pub fn find_artifact(
    console: &ProjectConsole<'_>,
    context: &CliContext,
    experiment_num: i32,
    value: &str,
) -> anyhow::Result<ArtifactResponse> {
    let mut artifacts = console.find(experiment(experiment_num), |client, project| {
        client.list_artifacts(&project.namespace, &project.name, experiment_num)
    })?;
    let index = select_artifact(
        artifacts
            .items
            .iter()
            .map(|artifact| (artifact.id.as_str(), artifact.name.as_str())),
        value,
        experiment_num,
    )?
    .ok_or_else(|| artifact(experiment_num, value).missing_from(console.project(), context))?;
    Ok(artifacts.items.swap_remove(index))
}

/// Find the artifact `value` names among `(id, name)` pairs: by id first, else by a
/// name only one artifact has. `None` when none is named.
fn select_artifact<'a>(
    items: impl IntoIterator<Item = (&'a str, &'a str)>,
    value: &str,
    experiment: i32,
) -> Result<Option<usize>, CliError> {
    let mut matches = Vec::new();
    for (index, (id, name)) in items.into_iter().enumerate() {
        if id == value {
            return Ok(Some(index));
        }
        if name == value {
            matches.push((index, id));
        }
    }
    match matches.as_slice() {
        [] => Ok(None),
        [(index, _)] => Ok(Some(*index)),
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

    const ARTIFACTS: [(&str, &str); 3] = [("a1", "weights"), ("a2", "weights"), ("a3", "logs")];

    #[rstest]
    #[case::by_id("a2", Some(1))]
    #[case::by_unique_name("logs", Some(2))]
    #[case::unknown("missing", None)]
    fn given_an_id_or_a_name_when_selecting_an_artifact_then_it_is_found_when_it_names_one(
        #[case] value: &str,
        #[case] index: Option<usize>,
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
}
