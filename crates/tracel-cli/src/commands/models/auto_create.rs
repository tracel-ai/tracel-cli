use anyhow::Context;
use clap::Args;
use tracel_client::console::model::request::CreateModelRequest;

use crate::command::Project;
use crate::console::ProjectConsole;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::Unanswered;

/// What a command that sends a version to a model does when the model is missing: the
/// `--auto-create` flag, and the `--description` of the model it creates.
#[derive(Args, Debug)]
pub struct AutoCreate {
    /// Create the model if it's missing (true or false)
    #[arg(long, value_name = "BOOL")]
    auto_create: Option<bool>,
    /// Describe a model it creates
    #[arg(long, requires = "auto_create", value_name = "TEXT")]
    description: Option<String>,
}

/// What to do about a model that isn't there.
#[derive(Debug, PartialEq)]
enum Creation {
    Create,
    /// Create it if the user says yes.
    Ask,
    /// Fail, since the user said not to or can't be asked.
    Refuse,
}

impl Creation {
    fn of(auto_create: Option<bool>, can_ask: bool) -> Self {
        match (auto_create, can_ask) {
            (Some(true), _) => Self::Create,
            (Some(false), _) | (None, false) => Self::Refuse,
            (None, true) => Self::Ask,
        }
    }
}

impl AutoCreate {
    /// Fail when `--description` comes without `--auto-create true`.
    pub fn validate(&self) -> Result<(), CliError> {
        if self.description.is_some() && self.auto_create != Some(true) {
            return Err(CliError::new(
                ErrorKind::Usage,
                "--description needs --auto-create true.",
            ));
        }
        Ok(())
    }

    /// Make sure model `name` exists, creating it when `--auto-create` says so or the user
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
        match Creation::of(self.auto_create, context.terminal().is_interactive()) {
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
            "Pass --auto-create true to create it.",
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
            None => ask_description(self.auto_create, name, context)?,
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

/// Ask for the description of the model to create, unless `--auto-create` already said to
/// create it, in which case no one is waiting to be asked.
fn ask_description(
    auto_create: Option<bool>,
    name: &str,
    context: &CliContext,
) -> anyhow::Result<Option<String>> {
    match auto_create {
        Some(_) => Ok(None),
        None => {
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
    }
}

fn refusal(name: &str, project: &Project) -> CliError {
    CliError::new(ErrorKind::Usage, format!("No model '{name}' in {project}."))
        .with_hint("Pass --auto-create true to create it.")
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::ErrorReport;
    use crate::helpers::ProjectSource;

    fn flags(auto_create: Option<bool>, description: Option<&str>) -> AutoCreate {
        AutoCreate {
            auto_create,
            description: description.map(str::to_string),
        }
    }

    #[rstest]
    #[case::nothing(None, None)]
    #[case::creating_without_describing(Some(true), None)]
    #[case::creating_with_a_description(Some(true), Some("Weights"))]
    #[case::not_creating_without_describing(Some(false), None)]
    fn given_flags_that_agree_when_validating_them_then_they_are_accepted(
        #[case] auto_create: Option<bool>,
        #[case] description: Option<&str>,
    ) {
        let validated = flags(auto_create, description).validate();

        assert!(validated.is_ok());
    }

    #[rstest]
    #[case::no_say(None)]
    #[case::not_creating(Some(false))]
    fn given_a_description_for_a_model_that_is_not_to_be_created_when_validating_the_flags_then_it_is_a_usage_error(
        #[case] auto_create: Option<bool>,
    ) {
        let error = flags(auto_create, Some("Weights")).validate().unwrap_err();

        assert_eq!(error.kind, ErrorKind::Usage);
    }

    #[rstest]
    #[case::told_to_create_that_can_be_asked(Some(true), true, Creation::Create)]
    #[case::told_to_create_that_cannot_be_asked(Some(true), false, Creation::Create)]
    #[case::told_not_to_create(Some(false), true, Creation::Refuse)]
    #[case::not_told_that_cannot_be_asked(None, false, Creation::Refuse)]
    #[case::not_told_that_can_be_asked(None, true, Creation::Ask)]
    fn given_a_model_that_is_missing_when_choosing_what_to_do_then_the_user_is_asked_only_when_nothing_said_and_they_can_answer(
        #[case] auto_create: Option<bool>,
        #[case] can_ask: bool,
        #[case] expected: Creation,
    ) {
        let creation = Creation::of(auto_create, can_ask);

        assert_eq!(creation, expected);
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
        assert_eq!(report.message, "No model 'weights' in alice/demo.");
        assert!(report.hint.unwrap().contains("--auto-create true"));
    }
}
