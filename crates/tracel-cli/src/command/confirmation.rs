use clap::Args;

use crate::ui::{Declined, Terminal, Unanswered};

/// The `--yes` flag and the question it skips. A command that asks before it acts flattens
/// it into its arguments, and asks when it is ready to act.
#[derive(Args, Clone, Debug)]
pub struct Confirmation {
    /// Go ahead without asking
    #[arg(long, short = 'y')]
    yes: bool,
}

/// What a command asks before it acts.
pub struct Question {
    /// The question, such as "Cancel it? A running job is stopped."
    pub text: String,
    /// What it is about, such as "Cancelling job 3".
    pub action: String,
    /// What --yes does without asking, such as "cancel".
    pub verb: &'static str,
    /// What the command ends on when the answer is no, such as "Job 3 was not cancelled."
    pub declined: String,
}

impl Confirmation {
    /// Fail as [`ask`](Self::ask) does when it would have to ask and no one can answer, so
    /// a command stops before the slow work that comes ahead of its question. `action` and
    /// `verb` are those of the question.
    pub fn check(&self, terminal: &Terminal, action: &str, verb: &str) -> anyhow::Result<()> {
        if self.yes {
            return Ok(());
        }
        terminal.require_confirmation(unanswered(action, verb, None))
    }

    /// Ask `question` unless `--yes` answers it, and stop the command unless the answer is
    /// yes.
    pub fn ask(self, terminal: &Terminal, question: Question) -> anyhow::Result<()> {
        let unanswered = unanswered(&question.action, question.verb, None);
        self.settle(terminal, question, unanswered)
    }

    /// Ask `question` with `warning` after it, once it has said `stops`, what the answer yes
    /// puts an end to, when it ends anything. With no one to answer, the error carries both.
    pub fn ask_naming(
        self,
        terminal: &Terminal,
        question: Question,
        warning: &str,
        stops: Option<&str>,
    ) -> anyhow::Result<()> {
        if self.yes {
            return Ok(());
        }
        let consequences: Vec<&str> = [Some(warning), stops].into_iter().flatten().collect();
        let consequences = consequences.join(" ");
        let unanswered = || unanswered(&question.action, question.verb, Some(&consequences));
        terminal.require_confirmation(unanswered())?;
        stops.into_iter().for_each(|stops| terminal.info(stops));
        let unanswered = unanswered();
        let question = Question {
            text: format!("{} {warning}", question.text),
            ..question
        };
        self.settle(terminal, question, unanswered)
    }

    fn settle(
        self,
        terminal: &Terminal,
        question: Question,
        unanswered: Unanswered,
    ) -> anyhow::Result<()> {
        if self.yes || terminal.confirm(&question.text, false, unanswered)? {
            return Ok(());
        }
        Err(Declined::new(question.declined).into())
    }
}

/// What the command says when no one can answer its question, with what the answer yes
/// would lead to.
fn unanswered(action: &str, verb: &str, consequences: Option<&str>) -> Unanswered {
    let message = match consequences {
        Some(consequences) => format!("{action} needs confirmation. {consequences}"),
        None => format!("{action} needs confirmation."),
    };
    Unanswered::new(message, format!("Pass --yes to {verb} without asking."))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::{ErrorKind, ErrorReport, classify};
    use crate::test_support::{arguments, quiet_terminal};

    #[rstest]
    #[case::answered_by_yes(&["--yes"], true)]
    #[case::not_answered(&[], false)]
    fn given_no_terminal_when_checking_a_confirmation_then_only_yes_lets_the_command_go_on(
        #[case] args: &[&str],
        #[case] goes_on: bool,
    ) {
        let confirmation: Confirmation = arguments(args);

        let checked = confirmation.check(&quiet_terminal(), "Linking alice/demo", "link it");

        assert_eq!(checked.is_ok(), goes_on);
    }

    #[test]
    fn given_no_terminal_and_no_yes_when_checking_a_confirmation_then_the_error_names_the_action_and_the_flag()
     {
        let confirmation: Confirmation = arguments(&[]);

        let error = confirmation
            .check(&quiet_terminal(), "Linking alice/demo", "link it")
            .unwrap_err();

        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::ConfirmationRequired);
        assert_eq!(report.message, "Linking alice/demo needs confirmation.");
        assert_eq!(report.hint, Some("Pass --yes to link it without asking."));
    }

    fn revoking_gpu_1() -> Question {
        Question {
            text: "Revoke gpu-1?".into(),
            action: "Revoking gpu-1".into(),
            verb: "revoke it",
            declined: "gpu-1 was not revoked.".into(),
        }
    }

    #[test]
    fn given_no_terminal_and_no_yes_when_asking_what_stops_then_the_error_carries_the_warning_and_what_stops()
     {
        let confirmation: Confirmation = arguments(&[]);

        let error = confirmation
            .ask_naming(
                &quiet_terminal(),
                revoking_gpu_1(),
                "It can never reconnect.",
                Some("support runs only on gpu-1, so it will stop serving."),
            )
            .unwrap_err();

        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::ConfirmationRequired);
        assert_eq!(
            report.message,
            "Revoking gpu-1 needs confirmation. It can never reconnect. support runs only on gpu-1, so it will stop serving."
        );
        assert_eq!(report.hint, Some("Pass --yes to revoke it without asking."));
    }

    #[test]
    fn given_nothing_that_stops_when_asking_with_no_one_to_answer_then_the_error_still_carries_the_warning()
     {
        let confirmation: Confirmation = arguments(&[]);

        let error = confirmation
            .ask_naming(
                &quiet_terminal(),
                revoking_gpu_1(),
                "It can never reconnect.",
                None,
            )
            .unwrap_err();

        assert_eq!(
            ErrorReport::new(&error).message,
            "Revoking gpu-1 needs confirmation. It can never reconnect."
        );
    }

    #[test]
    fn given_yes_when_asking_what_stops_then_the_command_goes_on() {
        let confirmation: Confirmation = arguments(&["--yes"]);

        let asked = confirmation.ask_naming(
            &quiet_terminal(),
            revoking_gpu_1(),
            "It can never reconnect.",
            Some("support stops."),
        );

        assert!(asked.is_ok());
    }
}
