use clap::Args;
use serde::Serialize;

use crate::command::{Account, Command, Effect};
use crate::context::CliContext;
use crate::ui::FlowResult;

/// Log out of the Tracel Console
#[derive(Args, Debug)]
pub struct LogOut;

/// Whether there was a login to end.
#[derive(Serialize)]
pub struct LoggedOut {
    pub logged_out: bool,
}

impl Command for LogOut {
    const NAME: &'static str = "logout";
    const EFFECT: Effect = Effect::Write;
    const RETURNS: &'static str =
        "Whether it `logged_out`, which is false when you weren't logged in.";
    type Scope = Account;
    type Output = FlowResult<LoggedOut>;

    fn run(self, _: Account, context: &CliContext) -> anyhow::Result<Self::Output> {
        let app_session = context.login().app_session()?;
        let was_logged_in = app_session.stored()?.is_some();
        app_session.sign_out()?;

        let summary = if was_logged_in {
            "Logged out."
        } else {
            "Already logged out."
        };
        Ok(FlowResult::new(
            LoggedOut {
                logged_out: was_logged_in,
            },
            summary,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::context;

    #[test]
    fn given_no_login_when_logging_out_then_it_says_it_was_already_logged_out() {
        let result = LogOut.run(Account, &context(&[])).unwrap();

        assert_eq!(result.summary, "Already logged out.");
        assert!(!result.data.logged_out);
    }
}
