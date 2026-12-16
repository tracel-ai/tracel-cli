use anyhow::Context;
use clap::Args;
use tracel_client::console::model::request::CreateModelRequest;

use crate::command::Project;
use crate::console::ProjectConsole;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};

/// What a command that sends a version to a model does when the model is missing: the
/// `--create` flag, and the `--description` of the model it creates.
#[derive(Args, Debug)]
pub struct ModelCreator {
    /// Create the model if it's missing
    #[arg(long)]
    create: bool,
    /// Describe a model it creates
    #[arg(long, requires = "create", value_name = "TEXT")]
    description: Option<String>,
}

impl ModelCreator {
    /// Make sure model `name` exists, creating it when `--create` says so.
    pub fn ensure_model(
        self,
        console: &ProjectConsole,
        name: &str,
        context: &CliContext,
    ) -> anyhow::Result<()> {
        let existing = console
            .look_for(|client, project| client.get_model(&project.namespace, &project.name, name))
            .with_context(|| format!("Can't look up model '{name}'"))?;
        match (existing, self.create) {
            (Some(_), _) => Ok(()),
            (None, true) => self.create(console, name, context),
            (None, false) => Err(refusal(name, console.project()).into()),
        }
    }

    fn create(
        self,
        console: &ProjectConsole,
        name: &str,
        context: &CliContext,
    ) -> anyhow::Result<()> {
        let description = self.description;
        console.ask(|client, project| {
            client.create_model(
                &project.namespace,
                &project.name,
                CreateModelRequest {
                    name: name.to_string(),
                    description,
                },
            )
        })?;
        context.terminal().step(&format!("Created model '{name}'"));
        Ok(())
    }
}

fn refusal(name: &str, project: &Project) -> CliError {
    CliError::new(ErrorKind::Usage, format!("No model '{name}' in {project}."))
        .with_hint("Pass --create to create it.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{ErrorReport, classify};
    use crate::workspace::ProjectSource;

    #[test]
    fn given_a_missing_model_that_is_not_to_be_created_when_refusing_then_the_error_names_it_and_the_flag()
     {
        let project = Project {
            namespace: "alice".into(),
            name: "demo".into(),
            source: ProjectSource::Flag,
        };

        let error = anyhow::Error::new(refusal("weights", &project));

        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::Usage);
        assert!(
            report.message.contains("model 'weights'"),
            "{}",
            report.message
        );
        assert_eq!(report.hint, Some("Pass --create to create it."));
    }
}
