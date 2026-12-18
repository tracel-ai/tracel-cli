use std::io;
use std::time::SystemTime;

use clap::Args;
use serde::Serialize;

use crate::command::{Account, Command, Effect};
use crate::console::{ConnectError, login_needed};
use crate::context::CliContext;
use crate::ui::{Details, Human, Render, Timestamp};

/// Show who you are logged in as, with which credential, and when your login ends
///
/// `credential` is `api_key` when `TRACEL_API_KEY` is set and `login` otherwise. `login_ends_at`
/// is null when no login is stored, as when only an API key is set, and the user's `email` is
/// null when the Tracel Console has none.
#[derive(Args, Debug)]
pub struct ShowAuthStatus;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Credential {
    ApiKey,
    Login,
}

#[derive(Serialize)]
pub struct AuthStatus {
    pub credential: Credential,
    pub login_ends_at: Option<Timestamp>,
    pub user: User,
    pub environment: String,
    pub api_url: String,
}

#[derive(Serialize)]
pub struct User {
    pub username: String,
    pub email: Option<String>,
    pub namespace: String,
}

impl Command for ShowAuthStatus {
    const NAME: &'static str = "status";
    const EFFECT: Effect = Effect::Read;
    type Scope = Account;
    type Output = AuthStatus;

    fn run(self, _: Account, context: &CliContext) -> anyhow::Result<AuthStatus> {
        let login = context.login();
        let client = login
            .connect()
            .map_err(|error| not_connected(error, context))?;
        let credential = if login.uses_api_key() {
            Credential::ApiKey
        } else {
            Credential::Login
        };
        let app_session = login.app_session()?.stored()?;
        let user = client.user();

        Ok(AuthStatus {
            credential,
            login_ends_at: app_session.map(|session| Timestamp(session.refresh_token_expires_at)),
            user: User {
                username: user.username.clone(),
                email: user.email.clone(),
                namespace: user.namespace.clone(),
            },
            environment: context.environment_name(),
            api_url: context.api_url().to_string(),
        })
    }
}

/// Say why the credentials in use can't connect: there are none, they are refused, or it failed.
fn not_connected(error: ConnectError, context: &CliContext) -> anyhow::Error {
    let missing = matches!(
        error,
        ConnectError::NoCredentials | ConnectError::InvalidCredentials
    );
    if missing {
        login_needed(&error, context).into()
    } else {
        error.into()
    }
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
            .optional("Email", self.user.email.as_ref())
            .field("Namespace", &self.user.namespace)
            .field("API URL", &self.api_url)
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(format!("Logged in as {}.", self.user.username))
    }
}

fn time_left(until: SystemTime, now: SystemTime) -> String {
    let minutes = until.duration_since(now).unwrap_or_default().as_secs() / 60;
    let (days, hours, minutes) = (minutes / (24 * 60), minutes / 60 % 24, minutes % 60);
    if days > 0 {
        return format!("{days}d {hours}h");
    }
    if hours > 0 {
        return format!("{hours}h {minutes}m");
    }
    format!("{minutes}m")
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use rstest::rstest;

    use super::*;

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
