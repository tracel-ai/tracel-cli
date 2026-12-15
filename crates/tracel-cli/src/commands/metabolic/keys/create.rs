use std::io::{self, Write};
use std::path::Path;

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;
use tracel_client::console::metabolic::MetabolicClusterKeyResponse;
use tracel_client::{ApiErrorCode, ClientError};

use super::cluster_key::ClusterKey;
use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::secret::{DeliveredSecret, SecretDelivery};
use crate::ui::{Human, Layout, Outcome, Render, day};

const DEFAULT_DAYS: u32 = 90;
const MOST_DAYS: i64 = 36_500;

/// Create a key that lets clients call the cluster's models, and keep its secret in a file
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
        long,
        value_name = "DAYS",
        value_parser = clap::value_parser!(i64).range(1..=MOST_DAYS),
        conflicts_with = "no_expiry"
    )]
    expires: Option<i64>,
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
        let days = self.expires.unwrap_or(i64::from(DEFAULT_DAYS));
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
        match &self.secret.secret {
            Some(secret) => writeln!(out, "{secret}"),
            None => Ok(()),
        }
    }
}

impl Command for CreateKey {
    const NAME: &'static str = "create";
    const EFFECT: Effect = Effect::Write;
    type Scope = Project;
    type Output = Outcome;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Create key '{}'", self.name))
    }

    fn check(&self) -> Result<(), CliError> {
        self.secret.check()
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Outcome> {
        let cluster = ProjectCluster::find(project, context)?;
        let delivery = self.secret.stage()?;
        let expires_at = self.lifetime.expires_at(Utc::now());
        let minted = cluster
            .create_key(&self.name, expires_at.as_deref())
            .map_err(|error| explain_refusal(error, &self.name, &cluster, context))?;
        let delivered = delivery
            .deliver(minted.secret.as_str())
            .map_err(|error| secret_lost(&minted.key, &error, context))?;
        let summary = summary(&minted.key, delivered.secret_file.as_deref());
        let created = KeyCreated {
            key: ClusterKey::at(minted.key, Utc::now()),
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
    let created = format!("Created {}, which {lifetime}.", key.name);
    match secret_file {
        Some(path) => format!("{created} Its key is in {}.", path.display()),
        None => created,
    }
}

/// Explain why the Tracel Console refused to create the key `name`, when the refusal is about
/// the name or the credential. Any other error stays as it is.
fn explain_refusal(
    error: anyhow::Error,
    name: &str,
    cluster: &ProjectCluster<'_>,
    context: &CliContext,
) -> anyhow::Error {
    let refusal = match error.downcast_ref::<ClientError>() {
        Some(ClientError::CredentialNotAllowed) => {
            Some(credential_refused(context.login().uses_api_key()))
        }
        Some(ClientError::ApiError { body, .. })
            if matches!(body.code, ApiErrorCode::InvalidMetabolicClusterKeyName) =>
        {
            Some(CliError::new(
                ErrorKind::Usage,
                format!(
                    "Can't name a key '{name}' in {}: {}",
                    cluster.project(),
                    body.message
                ),
            ))
        }
        _ => None,
    };
    refusal.map_or(error, anyhow::Error::from)
}

/// The error for a credential that may not create keys: an API key never may, and a login may
/// on a Tracel Console that has been updated to let it.
fn credential_refused(uses_api_key: bool) -> CliError {
    match uses_api_key {
        true => CliError::new(
            ErrorKind::Forbidden,
            "An API key can't create a key for a cluster.",
        )
        .with_hint("Log in with `tracel login`, without TRACEL_API_KEY set, and run it again."),
        false => CliError::new(
            ErrorKind::Forbidden,
            "This Tracel Console doesn't let your login create a key for a cluster.",
        )
        .with_hint("Create the key on the cluster's Keys page in the Tracel Console."),
    }
}

/// The error for a key that exists but whose secret couldn't be saved, which nothing can
/// read again.
fn secret_lost(
    key: &MetabolicClusterKeyResponse,
    error: &io::Error,
    context: &CliContext,
) -> CliError {
    let revoke = context.command(&["metabolic", "keys", "revoke", &key.id]);
    CliError::new(
        ErrorKind::Internal,
        format!(
            "Created key '{}', but its secret couldn't be saved: {error}",
            key.name
        ),
    )
    .with_hint(format!(
        "The secret can't be shown again. Revoke the key with `{revoke}`, then create it again."
    ))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::commands::metabolic::sample;
    use crate::error::{ErrorReport, classify};
    use crate::test_support::{arguments, context, failure};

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
        assert!(
            ErrorReport::new(&error)
                .hint
                .unwrap()
                .contains("--secret-file")
        );
    }

    #[rstest]
    #[case::an_api_key(true, "TRACEL_API_KEY")]
    #[case::a_login(false, "Keys page")]
    fn given_a_credential_the_tracel_console_refuses_when_explaining_it_then_the_hint_says_what_to_do(
        #[case] uses_api_key: bool,
        #[case] hint: &str,
    ) {
        let error = anyhow::Error::new(credential_refused(uses_api_key));

        let report = ErrorReport::new(&error);

        assert_eq!(classify(&error), ErrorKind::Forbidden);
        assert!(report.hint.unwrap().contains(hint));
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

        let error = secret_lost(&key, &failed, &context);

        let error = anyhow::Error::new(error);
        let hint = ErrorReport::new(&error).hint.unwrap();
        assert!(hint.contains("keys revoke id-of-support-bot"), "{hint}");
    }
}
