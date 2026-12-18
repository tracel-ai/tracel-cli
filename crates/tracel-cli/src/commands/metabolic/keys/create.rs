use std::io;
use std::path::Path;

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;
use tracel_client::console::metabolic::MetabolicClusterKeyResponse;
use tracel_client::{ApiErrorCode, ClientError};

use super::cluster_key::ClusterKey;
use super::revoke::RevokeKey;
use crate::command::{Command, Effect, Project};
use crate::commands::login::LogIn;
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::secret::{DeliveredSecret, SecretDelivery};
use crate::ui::{Human, Layout, Outcome, Render, day};

const DEFAULT_DAYS: i64 = 90;
const MOST_DAYS: i64 = 36_500;

/// Create a key that lets clients call the cluster's models, and keep its secret in a file
///
/// Only a login can create a key: an API key fails with `FORBIDDEN`, and so does a login the
/// Tracel Console doesn't let create one. A name the Tracel Console refuses fails with `USAGE`.
#[derive(Args, Debug)]
pub struct CreateKey {
    /// Key name
    #[arg(value_name = "NAME", value_parser = NonEmptyStringValueParser::new())]
    pub name: String,
    #[command(flatten)]
    pub lifetime: Lifetime,
    #[command(flatten)]
    pub secret: SecretDelivery,
}

/// How long a key opens the cluster for.
#[derive(Args, Clone, Debug)]
pub struct Lifetime {
    /// Days the key lasts, from now [default: 90]
    #[arg(
        long = "expires",
        value_name = "DAYS",
        value_parser = clap::value_parser!(i64).range(1..=MOST_DAYS),
        conflicts_with = "no_expiry"
    )]
    expires_in_days: Option<i64>,
    /// Never expire
    #[arg(long)]
    no_expiry: bool,
}

impl Lifetime {
    /// When a key made at `now` expires, as RFC 3339, or `None` when it never does. The Tracel
    /// Console sets no expiry of its own.
    pub fn expires_at(&self, now: DateTime<Utc>) -> Option<String> {
        if self.no_expiry {
            return None;
        }
        let days = self.expires_in_days.unwrap_or(DEFAULT_DAYS);
        let expiry = now + Duration::days(days);
        Some(expiry.to_rfc3339_opts(SecondsFormat::Millis, true))
    }
}

/// The key that was created, its cluster's URL and where its secret went.
#[derive(Serialize)]
pub struct KeyCreated {
    #[serde(flatten)]
    pub key: ClusterKey,
    pub url: String,
    #[serde(flatten)]
    pub secret: DeliveredSecret,
}

impl Render for KeyCreated {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        self.secret.render(out)
    }
}

impl Command for CreateKey {
    const NAME: &'static str = "create";
    const EFFECT: Effect = Effect::Write;
    const RETURNS: &'static str = "The key as `metabolic keys list` shows it, with the cluster's `url`, the `secret_file` when the secret went to a file, and the `secret` with `--show-secret`.";
    type Scope = Project;
    type Output = Outcome;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Create key '{}'", self.name))
    }

    fn check(&self) -> Result<(), CliError> {
        self.secret.check()
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Outcome> {
        let delivery = self.secret.stage()?;
        let cluster = ProjectCluster::find(project, context)?;
        let now = Utc::now();
        let minted = cluster
            .create_key(&self.name, self.lifetime.expires_at(now).as_deref())
            .map_err(|error| explain_refusal(error, &self.name, cluster.project(), context))?;
        let delivered =
            delivery.deliver_or_explain(minted.secret.as_str(), context, |cause, shown| {
                secret_lost(&minted.key, cause, shown, context)
            })?;
        let summary = summary(&minted.key, delivered.secret_file.as_deref());
        let created = KeyCreated {
            key: ClusterKey::at(minted.key, now),
            url: cluster.url().to_string(),
            secret: delivered,
        };
        Ok(Outcome::from(created).ending_on(summary))
    }
}

/// What the command ends on: the key and when it expires, and the file its secret is in.
fn summary(key: &MetabolicClusterKeyResponse, secret_file: Option<&Path>) -> String {
    let lifetime = match &key.expires_at {
        Some(expiry) => format!("expires on {}", day(expiry)),
        None => "never expires".into(),
    };
    let created = format!("Created key '{}', which {lifetime}.", key.name);
    match secret_file {
        Some(path) => format!("{created} Its secret is in {}.", path.display()),
        None => created,
    }
}

/// Explain why the Tracel Console refused to create the key `name`, when the refusal is about
/// the name or the credential. Any other error stays as it is.
fn explain_refusal(
    error: anyhow::Error,
    name: &str,
    project: &Project,
    context: &CliContext,
) -> anyhow::Error {
    let refusal = match error.downcast_ref::<ClientError>() {
        Some(ClientError::CredentialNotAllowed) => {
            Some(credential_refused(context.login().uses_api_key(), context))
        }
        Some(ClientError::ApiError { body, .. })
            if matches!(body.code, ApiErrorCode::InvalidMetabolicClusterKeyName) =>
        {
            Some(CliError::new(
                ErrorKind::Usage,
                format!("Can't name a key '{name}' in {project}: {}", body.message),
            ))
        }
        _ => None,
    };
    refusal.map_or(error, anyhow::Error::from)
}

/// The error for a credential that may not create keys: an API key never may, and a refused
/// login means this Tracel Console doesn't let a login create one either.
fn credential_refused(uses_api_key: bool, context: &CliContext) -> CliError {
    match uses_api_key {
        true => {
            let log_in = context.console_command::<LogIn>(&[]);
            CliError::new(
                ErrorKind::Forbidden,
                "An API key can't create a key for a cluster.",
            )
            .with_hint(format!(
                "Run `{log_in}` without TRACEL_API_KEY set, then run this again."
            ))
        }
        false => CliError::new(
            ErrorKind::Forbidden,
            "This Tracel Console doesn't let your login create a key for a cluster.",
        )
        .with_hint("Create the key on the cluster's Keys page in the Tracel Console."),
    }
}

/// The error for a key that exists but whose secret couldn't be saved, which nothing can
/// read again once it is no longer on screen.
fn secret_lost(
    key: &MetabolicClusterKeyResponse,
    error: &io::Error,
    shown: bool,
    context: &CliContext,
) -> CliError {
    let revoke = context.command::<RevokeKey>(&[&key.id]);
    let advice = match shown {
        true => format!(
            "The secret was printed above and can't be shown again. Save it, or revoke the key \
             with `{revoke}` and create it again."
        ),
        false => format!(
            "The secret can't be shown again. Revoke the key with `{revoke}`, then create it again."
        ),
    };
    CliError::new(
        ErrorKind::Internal,
        format!(
            "Created key '{}', but its secret couldn't be saved: {error}",
            key.name
        ),
    )
    .with_hint(advice)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::commands::metabolic::sample;
    use crate::error::{ErrorReport, classify};
    use crate::test_support::{api_error, arguments, context, failure};
    use crate::workspace::ProjectSource;

    fn now() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-12-15T09:00:00Z")
            .unwrap()
            .to_utc()
    }

    #[rstest]
    #[case::by_default(&[], Some("2027-03-15T09:00:00.000Z"))]
    #[case::for_some_days(&["--expires", "30"], Some("2027-01-14T09:00:00.000Z"))]
    #[case::never(&["--no-expiry"], None)]
    fn given_how_long_a_key_lasts_when_asking_when_it_expires_then_the_tracel_console_is_sent_a_time(
        #[case] args: &[&str],
        #[case] expected: Option<&str>,
    ) {
        let lifetime: Lifetime = arguments(args);

        let expires_at = lifetime.expires_at(now());

        assert_eq!(expires_at.as_deref(), expected);
    }

    #[test]
    fn given_no_place_for_the_secret_when_creating_a_key_then_it_is_a_usage_error_before_a_login() {
        let error = failure(&[
            "metabolic",
            "keys",
            "create",
            "support-bot",
            "--project",
            "acme/chat",
        ]);

        assert_eq!(classify(&error), ErrorKind::Usage);
    }

    #[test]
    fn given_a_secret_file_that_exists_when_creating_a_key_then_it_conflicts_before_a_login() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("support.key");
        std::fs::write(&path, "kept").unwrap();

        let error = failure(&[
            "metabolic",
            "keys",
            "create",
            "support-bot",
            "--secret-file",
            path.to_str().unwrap(),
            "--project",
            "acme/chat",
        ]);

        assert_eq!(classify(&error), ErrorKind::Conflict);
    }

    #[test]
    fn given_an_api_key_the_tracel_console_refuses_when_explaining_it_then_the_hint_logs_in_to_that_console()
     {
        let context = context(&["--staging", "2", "--project", "acme/chat"]);

        let error = anyhow::Error::new(credential_refused(true, &context));

        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::Forbidden);
        let hint = report.hint.unwrap();
        assert!(hint.contains("`tracel login --staging 2`"), "{hint}");
        assert!(hint.contains("TRACEL_API_KEY"), "{hint}");
    }

    #[test]
    fn given_a_login_the_tracel_console_refuses_when_explaining_it_then_the_hint_points_to_the_console()
     {
        let context = context(&["--project", "acme/chat"]);

        let error = anyhow::Error::new(credential_refused(false, &context));

        assert_eq!(classify(&error), ErrorKind::Forbidden);
        assert!(ErrorReport::new(&error).hint.unwrap().contains("Keys page"));
    }

    fn acme_chat() -> Project {
        Project {
            namespace: "acme".into(),
            name: "chat".into(),
            source: ProjectSource::Flag,
        }
    }

    #[test]
    fn given_a_credential_the_client_refused_when_explaining_it_then_it_is_forbidden() {
        let context = context(&["--project", "acme/chat"]);
        let refused = anyhow::Error::new(ClientError::CredentialNotAllowed);

        let error = explain_refusal(refused, "support-bot", &acme_chat(), &context);

        assert_eq!(classify(&error), ErrorKind::Forbidden);
    }

    #[test]
    fn given_a_name_the_tracel_console_refuses_when_explaining_it_then_it_is_a_usage_error_naming_the_project()
     {
        let context = context(&["--project", "acme/chat"]);
        let refused =
            anyhow::Error::new(api_error(400, ApiErrorCode::InvalidMetabolicClusterKeyName));

        let error = explain_refusal(refused, "bad name", &acme_chat(), &context);

        assert_eq!(classify(&error), ErrorKind::Usage);
        let message = ErrorReport::new(&error).message.to_string();
        assert!(
            message.contains("'bad name'") && message.contains("acme/chat"),
            "{message}"
        );
    }

    #[test]
    fn given_any_other_error_when_explaining_it_then_it_stays_as_it_is() {
        let context = context(&["--project", "acme/chat"]);

        let error = explain_refusal(
            anyhow::anyhow!("boom"),
            "support-bot",
            &acme_chat(),
            &context,
        );

        assert_eq!(error.to_string(), "boom");
    }

    #[rstest]
    #[case::with_an_expiry(Some("2027-03-15T09:00:00.000Z"), "expires on")]
    #[case::without_one(None, "never expires")]
    fn given_a_created_key_when_summing_it_up_then_it_says_when_the_key_expires(
        #[case] expires_at: Option<&str>,
        #[case] said: &str,
    ) {
        let mut key = sample::key("support-bot");
        key.expires_at = expires_at.map(String::from);

        let summary = summary(&key, None);

        assert!(summary.contains("support-bot"), "{summary}");
        assert!(summary.contains(said), "{summary}");
    }

    #[test]
    fn given_a_key_whose_secret_went_to_a_file_when_summing_it_up_then_it_names_the_file() {
        let key = sample::key("support-bot");

        let summary = summary(&key, Some(Path::new("support.key")));

        assert!(summary.contains("support.key"), "{summary}");
    }

    #[test]
    fn given_a_secret_that_could_not_be_saved_when_saying_so_then_the_hint_revokes_the_key_by_its_id()
     {
        let key = sample::key("support-bot");
        let context = context(&["--project", "acme/chat"]);
        let failed = io::Error::other("disk full");

        let error = secret_lost(&key, &failed, false, &context);

        let error = anyhow::Error::new(error);
        let hint = ErrorReport::new(&error).hint.unwrap();
        assert!(hint.contains("keys revoke id-of-support-bot"), "{hint}");
    }

    #[test]
    fn given_a_secret_that_was_shown_when_saying_it_could_not_be_saved_then_the_hint_says_where_it_is()
     {
        let key = sample::key("support-bot");
        let context = context(&["--project", "acme/chat"]);
        let failed = io::Error::other("disk full");

        let error = secret_lost(&key, &failed, true, &context);

        let error = anyhow::Error::new(error);
        let hint = ErrorReport::new(&error).hint.unwrap();
        assert!(hint.contains("printed above"), "{hint}");
    }
}
