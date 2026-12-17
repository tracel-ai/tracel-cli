use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;

use crate::command::{Command, Confirmation, Effect, Project, Question};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::{FlowResult, Layout, when};

const REVOKE_VERB: &str = "revoke";

/// Revoke a key, so that clients using it are refused
#[derive(Args, Debug)]
#[command(mut_arg("yes", |yes| yes.help("Revoke without asking")))]
pub struct RevokeKey {
    /// Key name or id
    #[arg(value_name = "KEY", value_parser = NonEmptyStringValueParser::new())]
    pub key: String,
    #[command(flatten)]
    pub confirmation: Confirmation,
}

#[derive(Serialize)]
pub struct KeyRevoked {
    pub id: String,
    pub name: String,
    pub revoked: bool,
}

impl Command for RevokeKey {
    const NAME: &'static str = "revoke";
    const EFFECT: Effect = Effect::Destroy;
    const RETURNS: &'static str = "The key's `id` and `name`, and whether it is `revoked`.";
    type Scope = Project;
    type Output = FlowResult<KeyRevoked>;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Revoke key '{}'", self.key))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let terminal = context.terminal();
        self.confirmation
            .check(terminal, &revoking(&self.key), REVOKE_VERB)?;
        let cluster = ProjectCluster::find(project, context)?;
        let key = cluster.pick_key(cluster.keys()?, &self.key)?;
        if let Some(revoked_at) = &key.revoked_at {
            return Err(already_revoked(&key.name, revoked_at).into());
        }
        self.confirmation.ask(terminal, question(&key.name))?;
        cluster.revoke_key(&key)?;
        let summary = format!("Revoked key '{}'.", key.name);
        let revoked = KeyRevoked {
            id: key.id,
            name: key.name,
            revoked: true,
        };
        Ok(FlowResult::new(revoked, summary))
    }
}

fn revoking(value: &str) -> String {
    format!("Revoking key '{value}'")
}

fn question(name: &str) -> Question {
    Question {
        text: format!("Revoke {name}? Clients using it are refused."),
        action: revoking(name),
        verb: REVOKE_VERB,
        declined: format!("Key '{name}' was not revoked."),
    }
}

fn already_revoked(name: &str, revoked_at: &str) -> CliError {
    CliError::new(
        ErrorKind::Conflict,
        format!("Key '{name}' was already revoked at {}.", when(revoked_at)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{ErrorReport, classify};
    use crate::test_support::failure;

    #[test]
    fn given_no_terminal_and_no_yes_when_revoking_a_key_then_it_needs_yes_before_a_login() {
        let error = failure(&[
            "metabolic",
            "keys",
            "revoke",
            "support-bot",
            "--project",
            "acme/chat",
        ]);

        assert_eq!(classify(&error), ErrorKind::ConfirmationRequired);
        assert!(ErrorReport::new(&error).hint.unwrap().contains("--yes"));
    }

    #[test]
    fn given_a_revoked_key_when_saying_so_then_it_is_a_conflict_that_names_the_key() {
        let error = already_revoked("support-bot", "2026-12-10T09:00:00Z");

        let error = anyhow::Error::new(error);
        assert_eq!(classify(&error), ErrorKind::Conflict);
        assert!(ErrorReport::new(&error).message.contains("support-bot"));
    }
}
