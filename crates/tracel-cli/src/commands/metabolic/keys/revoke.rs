use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;
use tracel_client::console::metabolic::MetabolicClusterKeyResponse;

use super::named::{Named, named};
use crate::command::{Command, Confirmation, Effect, Project, Question};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::commands::metabolic::resource;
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
        let key = pick(&cluster, &self.key, context)?;
        if key.revoked_at.is_some() {
            return Err(already_revoked(&key).into());
        }
        self.confirmation.ask(terminal, question(&key.name))?;
        cluster.revoke_key(&key)?;
        let summary = format!("Revoked {}.", key.name);
        let revoked = KeyRevoked {
            id: key.id,
            name: key.name,
            revoked: true,
        };
        Ok(FlowResult::new(revoked, summary))
    }
}

fn pick(
    cluster: &ProjectCluster<'_>,
    value: &str,
    context: &CliContext,
) -> anyhow::Result<MetabolicClusterKeyResponse> {
    match named(cluster.keys()?, value) {
        Named::One(key) => Ok(key),
        Named::Missing => Err(resource::key(value)
            .missing_from(cluster.project(), context)
            .into()),
        Named::Several(keys) => Err(shared_name(value, &keys, cluster.project(), context).into()),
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

fn already_revoked(key: &MetabolicClusterKeyResponse) -> CliError {
    let revoked_at = key.revoked_at.as_deref().map(when).unwrap_or_default();
    CliError::new(
        ErrorKind::Conflict,
        format!("Key '{}' was already revoked at {revoked_at}.", key.name),
    )
}

/// The error for a name that several keys that haven't been revoked share, with their ids.
fn shared_name(
    value: &str,
    keys: &[MetabolicClusterKeyResponse],
    project: &Project,
    context: &CliContext,
) -> CliError {
    let created: Vec<String> = keys
        .iter()
        .map(|key| format!("{} (created {})", key.id, when(&key.created_at)))
        .collect();
    let list = context.command(&["metabolic", "keys", "list"]);
    CliError::new(
        ErrorKind::Conflict,
        format!("Several keys of {project} are named '{value}'."),
    )
    .with_hint(format!(
        "Revoke one by its id: {}. `{list}` shows them all.",
        created.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::metabolic::sample;
    use crate::error::{ErrorReport, classify};
    use crate::helpers::ProjectSource;
    use crate::test_support::{context, failure};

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
    fn given_live_keys_sharing_a_name_when_saying_so_then_it_is_a_conflict_whose_hint_names_each_id()
     {
        let keys: Vec<_> = ["k-1", "k-2"]
            .into_iter()
            .map(|id| {
                let mut key = sample::key("support-bot");
                key.id = id.into();
                key
            })
            .collect();
        let project = Project {
            namespace: "acme".into(),
            name: "chat".into(),
            source: ProjectSource::Flag,
        };
        let context = context(&["--project", "acme/chat"]);

        let error = shared_name("support-bot", &keys, &project, &context);

        let error = anyhow::Error::new(error);
        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::Conflict);
        let hint = report.hint.unwrap();
        assert!(hint.contains("k-1") && hint.contains("k-2"), "{hint}");
    }
}
