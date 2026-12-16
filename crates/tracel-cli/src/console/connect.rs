use std::time::Duration;

use tracel_client::ClientError;
use tracel_client::console::Client;
use url::Url;

use super::log_in;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};

/// Why connecting to the Tracel Console failed.
#[derive(thiserror::Error, Debug)]
pub enum ConnectError {
    #[error("Not logged in.")]
    NoCredentials,
    #[error("Your login has ended.")]
    InvalidCredentials,
    #[error("TRACEL_API_KEY was rejected: it's invalid, expired or revoked.")]
    ApiKeyRefused,
    #[error(transparent)]
    SessionStore(ClientError),
    #[error(transparent)]
    VersionRefused(ClientError),
    #[error("Can't reach the Tracel Console at {0}.")]
    ServerConnectionError(Url),
}

/// How long to wait before each new attempt to reach the Tracel Console.
const RETRY_DELAYS: [Duration; 3] = [
    Duration::from_millis(250),
    Duration::from_millis(500),
    Duration::from_secs(1),
];

/// Connect to the Tracel Console, logging in first when there is no login and the user
/// can answer.
pub fn connect(context: &CliContext) -> anyhow::Result<Client> {
    let mut delays = RETRY_DELAYS.into_iter();
    let mut logged_in = false;
    loop {
        match context.login().connect() {
            Ok(client) => return Ok(client),
            Err(error @ (ConnectError::InvalidCredentials | ConnectError::NoCredentials))
                if !logged_in =>
            {
                if !context.terminal().is_interactive() {
                    return Err(login_needed(&error, context).into());
                }
                context.terminal().warning(&error.to_string());
                log_in(context)?;
                logged_in = true;
            }
            Err(error @ ConnectError::ServerConnectionError(_)) => match delays.next() {
                Some(delay) => std::thread::sleep(delay),
                None => return Err(error.into()),
            },
            Err(error) => return Err(error.into()),
        }
    }
}

/// Build the error for a command that needs a login and has none.
pub fn login_needed(error: &ConnectError, context: &CliContext) -> CliError {
    CliError::new(ErrorKind::NotAuthenticated, error.to_string()).with_hint(format!(
        "Run `{}`, or set TRACEL_API_KEY.",
        context.remedies().log_in
    ))
}

#[cfg(test)]
mod tests {
    use crate::error::ErrorReport;
    use crate::test_support::failure;

    #[test]
    fn given_no_login_to_a_staging_console_when_connecting_then_the_hint_logs_in_to_that_one() {
        let error = failure(&[
            "projects",
            "list",
            "--staging",
            "2",
            "--project",
            "alice/demo",
        ]);

        let hint = ErrorReport::new(&error).hint.unwrap();
        assert!(hint.contains("`tracel login --staging 2`"), "{hint}");
    }
}
