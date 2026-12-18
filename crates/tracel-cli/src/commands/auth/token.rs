use std::io::{self, Write};

use clap::Args;
use serde::Serialize;
use tracel_client::ClientError;

use crate::command::{Account, Command, Effect};
use crate::commands::login::LogIn;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::{Human, Layout, Render};

/// Print an access token of your login for scripts
///
/// It prints the login's token even when `TRACEL_API_KEY` is set, and renews it first when it has
/// expired. With `auto` output it prints the bare token, so `$(tracel auth token)` is the token.
#[derive(Args, Debug)]
pub struct PrintAccessToken;

/// Printed bare for `$(tracel auth token)`.
#[derive(Serialize)]
pub struct AccessToken {
    pub access_token: String,
}

impl Command for PrintAccessToken {
    const NAME: &'static str = "token";
    const EFFECT: Effect = Effect::Read;
    type Scope = Account;
    type Output = AccessToken;

    /// It draws nothing: its bare value is read by other programs.
    fn layout(&self) -> Layout {
        Layout::Bare
    }

    fn run(self, _: Account, context: &CliContext) -> anyhow::Result<AccessToken> {
        let app_session = context.login().app_session()?;
        let access_token = app_session.access_token().map_err(|e| -> anyhow::Error {
            match e {
                ClientError::AppSessionEnded => not_logged_in(context).into(),
                e => e.into(),
            }
        })?;

        Ok(AccessToken {
            access_token: access_token.as_str().to_string(),
        })
    }
}

fn not_logged_in(context: &CliContext) -> CliError {
    let log_in = context.console_command::<LogIn>(&[]);
    CliError::new(ErrorKind::NotAuthenticated, "Not logged in.")
        .with_hint(format!("Run `{log_in}`."))
}

impl Render for AccessToken {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        writeln!(out, "{}", self.access_token)
    }
}

#[cfg(test)]
mod tests {
    use crate::error::ErrorReport;
    use crate::test_support::failure;

    #[test]
    fn given_no_login_to_a_staging_console_when_asking_for_a_token_then_the_hint_logs_in_to_that_one()
     {
        let error = failure(&["auth", "token", "--staging", "2"]);

        let hint = ErrorReport::new(&error).hint.unwrap();
        assert!(hint.contains("`tracel login --staging 2`"), "{hint}");
    }
}
