use std::fmt::Debug;

use clap::Args;

use super::Effect;
use super::scope::Scope;
use crate::context::CliContext;
use crate::error::CliError;
use crate::ui::{Layout, Outcome};

/// A command: a type whose fields are its arguments and whose doc comment is its help.
pub trait Command: Args + Debug + 'static {
    const NAME: &'static str;
    const EFFECT: Effect;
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
