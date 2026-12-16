use anyhow::Context;
use clap::Args;
use tracel_client::console::model::request::CreateModelRequest;

use crate::command::Project;
use crate::console::ProjectConsole;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::Unanswered;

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

/// What to do about a model that isn't there.
#[derive(Debug, PartialEq)]
enum Creation {
    Create,
    /// Create it if the user says yes.
    Ask,
    /// Fail, since the user can't be asked.
    Refuse,
}

impl Creation {
    fn of(create: bool, can_ask: bool) -> Self {
        match (create, can_ask) {
            (true, _) => Self::Create,
            (false, true) => Self::Ask,
            (false, false) => Self::Refuse,
        }
    }
}

impl ModelCreator {
    /// Make sure model `name` exists, creating it when `--create` says so or the user
    /// agrees. False when the user declined to create it.
    pub fn ensure_model(
        self,
        console: &ProjectConsole,
        name: &str,
        context: &CliContext,
    ) -> anyhow::Result<bool> {
        let existing = console
            .look_for(|client, project| client.get_model(&project.namespace, &project.name, name))
            .with_context(|| format!("Can't look up model '{name}'"))?;
        match existing {
            Some(_) => Ok(true),
            None => self.create_missing(console, name, context),
        }
    }

    fn create_missing(
        self,
        console: &ProjectConsole,
        name: &str,
        context: &CliContext,
    ) -> anyhow::Result<bool> {
        match Creation::of(self.create, context.terminal().is_interactive()) {
            Creation::Create => self.create(console, name, context).map(|()| true),
            Creation::Ask => self.create_if_confirmed(console, name, context),
            Creation::Refuse => Err(refusal(name, console.project()).into()),
        }
    }

    fn create_if_confirmed(
        self,
        console: &ProjectConsole,
        name: &str,
        context: &CliContext,
    ) -> anyhow::Result<bool> {
        let unanswered = Unanswered::new(
            format!("Creating model '{name}' needs confirmation."),
            "Pass --create to create it.",
        );
        let confirmed =
            context
                .terminal()
                .confirm(&format!("Create model '{name}'?"), false, unanswered)?;
        if !confirmed {
            return Ok(false);
        }
        self.create(console, name, context)?;
        Ok(true)
    }

    fn create(
        self,
        console: &ProjectConsole,
        name: &str,
        context: &CliContext,
    ) -> anyhow::Result<()> {
        let description = match self.description {
            Some(description) => Some(description),
            None if self.create => None,
            None => read_description(name, context)?,
        };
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

/// Ask the user for the description of the model to create. None when they leave it empty.
fn read_description(name: &str, context: &CliContext) -> anyhow::Result<Option<String>> {
    let unanswered = Unanswered::new(
        format!("Creating model '{name}' needs a description."),
        "Pass --description <text>.",
    );
    let description = context
        .terminal()
        .input("Description (optional)", unanswered)?;
    let description = description.trim();
    Ok((!description.is_empty()).then(|| description.to_string()))
}

fn refusal(name: &str, project: &Project) -> CliError {
    CliError::new(ErrorKind::Usage, format!("No model '{name}' in {project}."))
        .with_hint("Pass --create to create it.")
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::{ErrorReport, classify};
    use crate::workspace::ProjectSource;

    #[rstest]
    #[case::told_to(true, false, Creation::Create)]
    #[case::told_to_on_a_terminal(true, true, Creation::Create)]
    #[case::not_told_on_a_terminal(false, true, Creation::Ask)]
    #[case::not_told_and_unable_to_ask(false, false, Creation::Refuse)]
    fn given_what_the_user_said_and_can_answer_when_a_model_is_missing_then_it_is_created_asked_about_or_refused(
        #[case] create: bool,
        #[case] can_ask: bool,
        #[case] expected: Creation,
    ) {
        assert_eq!(Creation::of(create, can_ask), expected);
    }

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
