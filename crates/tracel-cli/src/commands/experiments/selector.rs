use tracel_client::console::experiment::response::ExperimentDetailsResponse;

use super::resource::experiment;
use crate::console::ProjectConsole;
use crate::error::{CliError, ErrorKind};

/// Which experiment a command works on: the one with this number, or the newest.
#[derive(Debug, Clone)]
pub enum ExperimentSelector {
    Number(i32),
    Latest,
}

pub fn parse_experiment(value: &str) -> Result<ExperimentSelector, String> {
    if value == "latest" {
        return Ok(ExperimentSelector::Latest);
    }
    match value.parse::<i32>() {
        Ok(number) if number > 0 => Ok(ExperimentSelector::Number(number)),
        _ => Err("Expected an experiment number or latest.".into()),
    }
}

impl ExperimentSelector {
    /// Find the experiment this names in the project.
    pub fn find(&self, console: &ProjectConsole<'_>) -> anyhow::Result<ExperimentDetailsResponse> {
        match *self {
            Self::Number(num) => console.find(experiment(num), |client, project| {
                client.get_experiment(&project.namespace, &project.name, num)
            }),
            Self::Latest => console
                .ask(|client, project| {
                    client.get_project_latest_experiment(&project.namespace, &project.name)
                })?
                .ok_or_else(|| {
                    CliError::new(ErrorKind::NotFound, "No experiments in this project yet.").into()
                }),
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[test]
    fn given_latest_when_parsing_an_experiment_then_it_selects_the_latest() {
        let selector = parse_experiment("latest").unwrap();

        assert!(matches!(selector, ExperimentSelector::Latest));
    }

    #[test]
    fn given_a_number_when_parsing_an_experiment_then_it_selects_that_experiment() {
        let selector = parse_experiment("42").unwrap();

        assert!(matches!(selector, ExperimentSelector::Number(42)));
    }

    #[rstest]
    #[case::zero("0")]
    #[case::negative("-1")]
    #[case::text("v7")]
    fn given_anything_else_when_parsing_an_experiment_then_it_is_refused(#[case] value: &str) {
        let parsed = parse_experiment(value);

        assert!(parsed.is_err());
    }
}
