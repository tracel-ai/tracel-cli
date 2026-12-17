use std::fmt::Debug;

use clap::Args;

use super::scope::Scope;
use super::{CommandLine, Effect};
use crate::context::{CliContext, Suggester};
use crate::error::CliError;
use crate::ui::{Layout, Outcome, Terminal};

/// A command: a type whose fields are its arguments and whose doc comment is its help.
pub trait Command: Args + Debug + 'static {
    const NAME: &'static str;
    const EFFECT: Effect;
    /// One sentence on what its JSON holds, ending with a full stop: what `data` is, and
    /// what a flag changes in it.
    const RETURNS: &'static str;
    /// Where it works, found before it runs.
    type Scope: Scope;
    type Output: Into<Outcome>;

    /// How it shows on a terminal.
    fn layout(&self) -> Layout {
        Self::EFFECT.layout(&about::<Self>())
    }

    /// Refuse arguments that can't go together, which clap can't see. It comes before the
    /// scope is looked for, so the same error shows wherever the command is run.
    fn check(&self) -> Result<(), CliError> {
        Ok(())
    }

    /// Take, into its clap definition `command`, what the command line holds beyond it,
    /// such as the flags of the job `run` names, which only the command line reveals.
    fn extend(command: clap::Command, _: &CommandLine<'_>) -> clap::Command {
        command
    }

    /// The command whose long help it prints instead of running, made from `tracel`, the
    /// command line it is part of, when it was asked for its help; `terminal` shows what
    /// making it takes, and `suggester` writes the commands its errors suggest. A command
    /// takes `--help` itself when its help depends on more than its definition, as `run`'s
    /// does on the flags of the job it names.
    fn help(
        &self,
        _: &clap::Command,
        _: &Terminal,
        _: &Suggester,
    ) -> Option<anyhow::Result<clap::Command>> {
        None
    }

    fn run(self, scope: Self::Scope, context: &CliContext) -> anyhow::Result<Self::Output>;
}

/// The first line of the help of `C`.
fn about<C: Command>() -> String {
    let clap = C::augment_args(clap::Command::new(C::NAME));
    clap.get_about()
        .map(ToString::to_string)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Project;

    /// Forget the song
    #[derive(Args, Debug)]
    struct Forget;

    impl Command for Forget {
        const NAME: &'static str = "forget";
        const EFFECT: Effect = Effect::Destroy;
        const RETURNS: &'static str = "Nothing.";
        type Scope = Project;
        type Output = Outcome;

        fn run(self, _: Project, _: &CliContext) -> anyhow::Result<Outcome> {
            Ok(Outcome::streamed())
        }
    }

    #[test]
    fn given_a_command_that_destroys_when_it_does_not_say_how_it_shows_then_its_help_opens_a_session()
     {
        let layout = Forget.layout();

        assert!(matches!(layout, Layout::Flow(what) if what == "Forget the song"));
    }
}
