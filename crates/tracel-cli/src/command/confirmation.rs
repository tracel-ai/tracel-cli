use clap::Args;

use crate::ui::{Declined, Terminal, Unanswered};

/// The `--yes` flag and the question it skips. A command that asks before it acts flattens
/// it into its arguments, and asks when it is ready to act.
#[derive(Args, Debug)]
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
    /// Ask `question` unless `--yes` answers it, and stop the command unless the answer is
    /// yes.
    pub fn ask(self, terminal: &Terminal, question: Question) -> anyhow::Result<()> {
        let unanswered = Unanswered::new(
            format!("{} needs confirmation.", question.action),
            format!("Pass --yes to {} without asking.", question.verb),
        );
        if self.yes || terminal.confirm(&question.text, false, unanswered)? {
            return Ok(());
        }
        Err(Declined::new(question.declined).into())
    }
}
