use std::io::{self, Write};
use std::time::SystemTime;

use clap::{Args, Subcommand};
use serde::Serialize;
use tracel_client::ClientError;

use crate::console::{ConnectError, login_needed};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::{Details, Human, Layout, Outcome, Render, Timestamp};

#[derive(Args, Debug)]
pub struct AuthArgs {
    #[command(subcommand)]
    pub command: AuthCommands,
}

#[derive(Subcommand, Debug)]
pub enum AuthCommands {
    /// Print an access token of your login for scripts
    Token,
    /// Show the credential in use and when your login ends
    Status,
}

impl AuthArgs {
    /// `token` draws nothing: its bare value is read by other programs.
    pub fn layout(&self) -> Layout {
        match self.command {
            AuthCommands::Token => Layout::Bare,
            AuthCommands::Status => Layout::Read,
        }
    }
}

pub fn handle_command(args: AuthArgs, context: CliContext) -> anyhow::Result<Outcome> {
    match args.command {
        AuthCommands::Token => Ok(access_token(&context)?.into()),
        AuthCommands::Status => Ok(status(&context)?.into()),
    }
}

/// Printed bare for `$(tracel auth token)`.
#[derive(Serialize)]
struct AccessToken {
    access_token: String,
}

impl Render for AccessToken {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        writeln!(out, "{}", self.access_token)
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Credential {
    ApiKey,
    Login,
}

#[derive(Serialize)]
struct AuthStatus {
    credential: Credential,
    login_ends_at: Option<Timestamp>,
    user: User,
    environment: String,
}

#[derive(Serialize)]
struct User {
    username: String,
    namespace: String,
}

impl Render for AuthStatus {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        let credential = match self.credential {
            Credential::ApiKey => "TRACEL_API_KEY",
            Credential::Login => "login",
        };
        let now = SystemTime::now();
        let login = match self.login_ends_at {
            Some(Timestamp(end)) if now >= end => "ended".to_string(),
            Some(Timestamp(end)) => format!("ends in {}", time_left(end, now)),
            None => "none".to_string(),
        };
        Details::new()
            .field("Credential", credential)
            .field("Login", login)
            .field("Namespace", &self.user.namespace)
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(format!("Logged in as {}.", self.user.username))
    }
}

fn access_token(context: &CliContext) -> anyhow::Result<AccessToken> {
    let app_session = context.login().app_session()?;
    let access_token = app_session.access_token().map_err(|e| -> anyhow::Error {
        match e {
            ClientError::AppSessionEnded => {
                let log_in = context.console_command(&["login"]);
                CliError::new(ErrorKind::NotAuthenticated, "Not logged in.")
                    .with_hint(format!("Run `{log_in}`."))
                    .into()
            }
            e => e.into(),
        }
    })?;

    Ok(AccessToken {
        access_token: access_token.as_str().to_string(),
    })
}

fn status(context: &CliContext) -> anyhow::Result<AuthStatus> {
    let login = context.login();
    let client = login.connect().map_err(|error| match error {
        ConnectError::NoCredentials | ConnectError::InvalidCredentials => {
            login_needed(&error, context).into()
        }
        error => anyhow::Error::from(error),
    })?;
    let credential = if login.uses_api_key() {
        Credential::ApiKey
    } else {
        Credential::Login
    };
    let app_session = login.app_session()?.stored()?;

    Ok(AuthStatus {
        credential,
        login_ends_at: app_session.map(|session| Timestamp(session.refresh_token_expires_at)),
        user: User {
            username: client.user().username.clone(),
            namespace: client.user().namespace.clone(),
        },
        environment: context.environment_name(),
    })
}

fn time_left(until: SystemTime, now: SystemTime) -> String {
    let minutes = until.duration_since(now).unwrap_or_default().as_secs() / 60;
    let (days, hours, minutes) = (minutes / (24 * 60), minutes / 60 % 24, minutes % 60);
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use rstest::rstest;

    use super::*;
    use crate::error::ErrorReport;
    use crate::test_support::failure;

    #[test]
    fn given_no_login_to_a_staging_console_when_asking_for_a_token_then_the_hint_logs_in_to_that_one()
     {
        let error = failure(&["auth", "token", "--staging", "2"]);

        let hint = ErrorReport::new(&error).hint.unwrap();
        assert!(hint.contains("`tracel login --staging 2`"), "{hint}");
    }

    #[rstest]
    #[case::under_a_minute(59, "0m")]
    #[case::minutes(45 * 60, "45m")]
    #[case::hours(3 * 3600 + 5 * 60, "3h 5m")]
    #[case::days(6 * 86400 + 23 * 3600 + 59 * 60, "6d 23h")]
    fn given_the_time_until_a_login_expires_when_showing_it_then_it_reads_in_its_two_largest_units(
        #[case] seconds: u64,
        #[case] expected: &str,
    ) {
        let now = UNIX_EPOCH + Duration::from_secs(1_900_000_000);

        let left = time_left(now + Duration::from_secs(seconds), now);

        assert_eq!(left, expected);
    }

    #[test]
    fn given_an_expired_login_when_showing_the_time_left_then_no_time_is_left() {
        let now = UNIX_EPOCH + Duration::from_secs(1_900_000_000);

        let left = time_left(now - Duration::from_secs(60), now);

        assert_eq!(left, "0m");
    }
}
