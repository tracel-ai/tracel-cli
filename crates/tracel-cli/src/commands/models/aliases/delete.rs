use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;

use crate::command::{Command, Confirmation, Effect, Project, Question};
use crate::commands::models::resource::model_alias;
use crate::context::CliContext;
use crate::ui::{FlowResult, Layout};

/// Delete an alias
#[derive(Args, Debug)]
#[command(mut_arg("yes", |yes| yes.help("Delete without asking")))]
pub struct DeleteModelAlias {
    /// Model name
    #[arg(value_name = "MODEL", value_parser = NonEmptyStringValueParser::new())]
    pub model: String,
    /// Alias name
    #[arg(value_parser = NonEmptyStringValueParser::new())]
    pub alias: String,
    #[command(flatten)]
    pub confirmation: Confirmation,
}

#[derive(Serialize)]
pub struct AliasDeleted {
    pub model: String,
    pub alias: String,
    pub deleted: bool,
}

impl Command for DeleteModelAlias {
    const NAME: &'static str = "delete";
    const EFFECT: Effect = Effect::Destroy;
    const RETURNS: &'static str = "The `model` and the `alias`, and whether it was `deleted`.";
    type Scope = Project;
    type Output = FlowResult<AliasDeleted>;

    fn layout(&self) -> Layout {
        Layout::flow(format!(
            "Delete alias '{}' of model '{}'",
            self.alias, self.model
        ))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let question = question(&self.model, &self.alias);
        self.confirmation.ask(context.terminal(), question)?;
        let console = project.connect(context)?;
        console.find(model_alias(&self.model, &self.alias), |client, project| {
            client.remove_model_alias(&project.namespace, &project.name, &self.model, &self.alias)
        })?;
        let summary = format!("Deleted alias '{}' of '{}'.", self.alias, self.model);
        Ok(FlowResult::new(
            AliasDeleted {
                model: self.model,
                alias: self.alias,
                deleted: true,
            },
            summary,
        ))
    }
}

fn question(model: &str, alias: &str) -> Question {
    Question {
        text: format!("Delete it? '{alias}' stops naming a version of '{model}'."),
        action: format!("Deleting alias '{alias}' of model '{model}'"),
        verb: "delete",
        declined: format!("Alias '{alias}' of '{model}' was not deleted."),
    }
}

#[cfg(test)]
mod tests {
    use crate::error::{ErrorKind, ErrorReport, classify};
    use crate::test_support::failure;

    #[test]
    fn given_no_terminal_and_no_yes_when_deleting_an_alias_then_it_needs_yes_before_a_login() {
        let error = failure(&[
            "models",
            "aliases",
            "delete",
            "weights",
            "staging",
            "--project",
            "alice/demo",
        ]);

        assert_eq!(classify(&error), ErrorKind::ConfirmationRequired);
        assert!(ErrorReport::new(&error).hint.unwrap().contains("--yes"));
    }
}
