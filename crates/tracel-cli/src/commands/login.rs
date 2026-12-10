mod pending;

use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant, SystemTime};

use anyhow::Context;
use clap::Args;
use serde::Serialize;
use tracel_client::console::auth::{DeviceAuthClient, DeviceFlowError, DevicePollOutcome};
use tracel_client::console::{Client, TracelCredentials};
use url::Url;

use self::pending::{PendingLogin, PendingLoginStore};
use crate::console::{approval_instructions, log_in};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind, classify};
use crate::ui::{Layout, Outcome, Timestamp};

#[derive(Args, Debug)]
pub struct LoginArgs {
    /// Start a login and finish it later with --complete
    #[arg(long, conflicts_with = "complete")]
    pub no_wait: bool,
    /// Finish a login started with --no-wait
    #[arg(long)]
    pub complete: bool,
    /// Stop waiting after this many seconds
    #[arg(long, requires = "complete", value_name = "SECONDS")]
    pub timeout: Option<u64>,
}

impl LoginArgs {
    pub fn layout(&self) -> Layout {
        if self.no_wait {
            Layout::flow("Start a login to the Tracel Console")
        } else if self.complete {
            Layout::flow("Finish the pending login to the Tracel Console")
        } else {
            Layout::flow("Log in to the Tracel Console")
        }
    }
}

#[derive(Serialize)]
struct LoggedIn {
    username: String,
    environment: String,
}

/// Serialized with `"status": "pending"`.
#[derive(Serialize)]
#[serde(tag = "status", rename = "pending")]
struct LoginPending {
    verification_uri_complete: String,
    user_code: String,
    expires_at: Timestamp,
}

fn pending_logins(context: &CliContext) -> anyhow::Result<PendingLoginStore> {
    let sessions = context
        .login()
        .store()
        .context("Can't find where pending logins are kept")?;
    Ok(PendingLoginStore::beside(sessions))
}

fn start_pending_login(context: &CliContext) -> anyhow::Result<LoginPending> {
    let authorization = context.login().device_auth().start()?;
    let pending = PendingLogin::new(authorization, SystemTime::now())?;
    let store = pending_logins(context)?;
    store.save(&pending)?;

    let terminal = context.terminal();
    let approval_page = Url::parse(&pending.authorization.verification_uri_complete)?;
    terminal.info(&approval_instructions(
        terminal,
        &approval_page,
        &pending.authorization.user_code,
    ));
    terminal.outro(&format!(
        "Once you approve it, run `{}`.",
        context.console_command(&["login", "--complete"])
    ));

    Ok(LoginPending {
        verification_uri_complete: pending.authorization.verification_uri_complete,
        user_code: pending.authorization.user_code,
        expires_at: Timestamp(pending.expires_at),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PollDeadline {
    Expiry,
    Timeout,
}

impl PollDeadline {
    fn error(self, context: &CliContext) -> CliError {
        match self {
            Self::Expiry => CliError::new(
                ErrorKind::NotAuthenticated,
                "The pending login expired before it was approved.",
            )
            .with_hint(start_again(context)),
            Self::Timeout => CliError::new(ErrorKind::Timeout, "The login is still pending.")
                .with_hint(format!(
                    "Run `{}` again.",
                    context.console_command(&["login", "--complete"])
                )),
        }
    }
}

/// Suggest replacing a pending login that can't be approved any more.
fn start_again(context: &CliContext) -> String {
    let start = context.console_command(&["login", "--no-wait"]);
    format!("Start a new one with `{start}`.")
}

fn poll_window(
    expires_at: SystemTime,
    now: SystemTime,
    timeout: Option<Duration>,
    elapsed: Duration,
) -> (Duration, PollDeadline) {
    let remaining = expires_at.duration_since(now).unwrap_or_default();
    if let Some(timeout) = timeout {
        let timeout_remaining = timeout.saturating_sub(elapsed);
        if timeout_remaining < remaining {
            return (timeout_remaining, PollDeadline::Timeout);
        }
    }
    (remaining, PollDeadline::Expiry)
}

fn poll_backoff(interval: Duration) -> Duration {
    interval.saturating_add(Duration::from_secs(5))
}

fn poll_with_deadline(
    context: &CliContext,
    device_auth: &DeviceAuthClient,
    device_code: &str,
    remaining: Duration,
    deadline: PollDeadline,
) -> anyhow::Result<DevicePollOutcome> {
    let device_auth = device_auth.clone();
    let device_code = device_code.to_string();
    let (sender, receiver) = mpsc::channel();
    // The client's blocking HTTP timeout can exceed the remaining login time.
    std::thread::spawn(move || {
        let _ = sender.send(device_auth.poll(&device_code));
    });
    match receiver.recv_timeout(remaining) {
        Ok(Ok(outcome)) => Ok(outcome),
        Err(RecvTimeoutError::Timeout) => Err(deadline.error(context).into()),
        Ok(Err(DeviceFlowError::Client(error))) => {
            Err(anyhow::Error::new(error).context("Can't check the pending login"))
        }
        Ok(Err(error)) => Err(
            CliError::new(ErrorKind::NotAuthenticated, error.to_string())
                .with_hint(start_again(context))
                .into(),
        ),
        Err(RecvTimeoutError::Disconnected) => {
            Err(anyhow::anyhow!("The pending login check stopped."))
        }
    }
}

fn complete_pending_login(context: &CliContext, timeout: Option<u64>) -> anyhow::Result<()> {
    let started = Instant::now();
    let store = pending_logins(context)?;
    let mut pending = store.load()?.ok_or_else(|| {
        let start = context.console_command(&["login", "--no-wait"]);
        CliError::new(ErrorKind::NotFound, "No pending login.")
            .with_hint(format!("Start one with `{start}`."))
    })?;
    let timeout = timeout.map(Duration::from_secs);
    let expires_at = pending.expires_at;
    // The time left before the earlier deadline, or that deadline's error once it passed.
    let time_left = || match poll_window(expires_at, SystemTime::now(), timeout, started.elapsed())
    {
        (remaining, deadline) if remaining.is_zero() => {
            Err(anyhow::Error::from(deadline.error(context)))
        }
        window => Ok(window),
    };

    let result = (|| {
        let device_auth = context.login().device_auth();
        let mut interval = pending.authorization.interval().max(Duration::from_secs(1));
        let (mut remaining, _) = time_left()?;
        loop {
            std::thread::sleep(interval.min(remaining));
            let (left, deadline) = time_left()?;
            match poll_with_deadline(
                context,
                &device_auth,
                &pending.authorization.device_code,
                left,
                deadline,
            )? {
                DevicePollOutcome::Approved(issued) => {
                    context.login().app_session()?.sign_in(issued)?;
                    return Ok(());
                }
                DevicePollOutcome::SlowDown => {
                    interval = poll_backoff(interval);
                    pending.authorization.interval =
                        interval.as_secs().try_into().unwrap_or(i64::MAX);
                    store.save(&pending)?;
                }
                DevicePollOutcome::Pending => {}
            }
            remaining = time_left()?.0;
        }
    })();

    // Keep the pending login for timeouts and outages, so the command can run again.
    let finished = match &result {
        Ok(()) => true,
        Err(error) => classify(error) == ErrorKind::NotAuthenticated,
    };
    if finished {
        store.clear()?;
    }
    result
}

pub fn handle_command(args: LoginArgs, context: CliContext) -> anyhow::Result<Outcome> {
    if args.no_wait {
        return Ok(Outcome::data(start_pending_login(&context)?));
    }
    if args.complete {
        complete_pending_login(&context, args.timeout)?;
    } else {
        log_in(&context)?;
    }

    let credentials = TracelCredentials::app_session(context.login().app_session()?);
    let client = Client::connect(context.environment(), &credentials)?;

    if context.login().uses_api_key() {
        context
            .terminal()
            .warning("TRACEL_API_KEY is set, so other commands use it instead of this login.");
    }
    context
        .terminal()
        .outro(&format!("Logged in as {}.", client.user().username));

    Ok(Outcome::data(LoggedIn {
        username: client.user().username.clone(),
        environment: context.environment_name(),
    }))
}

#[cfg(test)]
mod tests {
    use std::time::UNIX_EPOCH;

    use super::*;
    use crate::error::ErrorReport;
    use crate::test_support::failure;

    #[test]
    fn given_no_pending_login_to_a_staging_console_when_completing_one_then_the_hint_starts_one_there()
     {
        let error = failure(&["login", "--complete", "--staging", "2"]);

        let hint = ErrorReport::new(&error).hint.unwrap();
        assert!(
            hint.contains("`tracel login --no-wait --staging 2`"),
            "{hint}"
        );
    }

    fn now() -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_900_000_000)
    }

    #[test]
    fn given_no_timeout_when_polling_a_login_then_it_polls_until_the_login_expires() {
        let expires_at = now() + Duration::from_secs(60);

        let window = poll_window(expires_at, now(), None, Duration::ZERO);

        assert_eq!(window, (Duration::from_secs(60), PollDeadline::Expiry));
    }

    #[test]
    fn given_a_timeout_after_the_expiry_when_polling_a_login_then_it_polls_until_the_login_expires()
    {
        let expires_at = now() + Duration::from_secs(60);

        let window = poll_window(
            expires_at,
            now(),
            Some(Duration::from_secs(90)),
            Duration::ZERO,
        );

        assert_eq!(window, (Duration::from_secs(60), PollDeadline::Expiry));
    }

    #[test]
    fn given_a_timeout_before_the_expiry_when_polling_a_login_then_it_polls_for_the_time_the_timeout_leaves()
     {
        let expires_at = now() + Duration::from_secs(60);

        let window = poll_window(
            expires_at,
            now(),
            Some(Duration::from_secs(30)),
            Duration::from_secs(10),
        );

        assert_eq!(window, (Duration::from_secs(20), PollDeadline::Timeout));
    }

    #[test]
    fn given_an_expired_login_when_polling_it_then_polling_stops_on_the_expiry() {
        let expires_at = now() - Duration::from_secs(1);

        let window = poll_window(
            expires_at,
            now(),
            Some(Duration::from_secs(30)),
            Duration::ZERO,
        );

        assert_eq!(window, (Duration::ZERO, PollDeadline::Expiry));
    }

    #[test]
    fn given_a_slow_down_when_polling_a_login_then_the_interval_grows_by_five_seconds() {
        let interval = poll_backoff(Duration::from_secs(7));

        assert_eq!(interval, Duration::from_secs(12));
    }
}
