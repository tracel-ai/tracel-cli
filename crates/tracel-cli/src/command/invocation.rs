use std::fmt::{self, Debug};

use super::scope::Scope;
use super::{Command, ReadyCommand, ScopeFlags};
use crate::ui::{Layout, Terminal};

/// A command with the arguments it was given, whatever its type.
#[derive(Debug)]
pub struct Invocation(Box<dyn ErasedCommand>);

impl Invocation {
    /// `command`, with the flags its scope takes.
    pub fn new<C: Command>(command: C, flags: <C::Scope as Scope>::Flags) -> Self {
        Self(Box::new(Scoped { command, flags }))
    }

    /// How it shows on a terminal.
    pub fn layout(&self) -> Layout {
        self.0.layout()
    }

    /// Whether it prints its own help instead of running.
    pub fn wants_help(&self) -> bool {
        self.0.wants_help()
    }

    /// The command whose long help it prints, made from `tracel`, the command line it is
    /// part of.
    pub fn help_command(
        &self,
        tracel: clap::Command,
        terminal: &Terminal,
    ) -> anyhow::Result<clap::Command> {
        self.0.help_command(tracel, terminal)
    }

    /// Find where it works, given the flags that say so. When its arguments don't go
    /// together, or that fails, the command fails with the error once it runs, so it is
    /// reported as any other.
    pub fn prepare(self, flags: &ScopeFlags<'_>) -> ReadyCommand {
        self.0.prepare(flags)
    }
}

/// A [`Command`] with the flags of its scope.
struct Scoped<C: Command> {
    command: C,
    flags: <C::Scope as Scope>::Flags,
}

impl<C: Command> Debug for Scoped<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Scoped")
            .field("command", &self.command)
            .field("flags", &self.flags)
            .finish()
    }
}

/// A [`Scoped`] command without its associated types, so any of them fits in an
/// [`Invocation`].
trait ErasedCommand: Debug {
    fn layout(&self) -> Layout;

    fn wants_help(&self) -> bool;

    fn help_command(
        &self,
        tracel: clap::Command,
        terminal: &Terminal,
    ) -> anyhow::Result<clap::Command>;

    fn prepare(self: Box<Self>, global: &ScopeFlags<'_>) -> ReadyCommand;
}

impl<C: Command> ErasedCommand for Scoped<C> {
    fn layout(&self) -> Layout {
        self.command.layout()
    }

    fn wants_help(&self) -> bool {
        self.command.wants_help()
    }

    fn help_command(
        &self,
        tracel: clap::Command,
        terminal: &Terminal,
    ) -> anyhow::Result<clap::Command> {
        self.command.help_command(tracel, terminal)
    }

    fn prepare(self: Box<Self>, global: &ScopeFlags<'_>) -> ReadyCommand {
        let Self { command, flags } = *self;
        let checked = command.check();
        let scope = C::Scope::resolve(global, flags);
        let project = scope.as_ref().ok().and_then(Scope::project);
        ReadyCommand::new(project, move |context| {
            checked?;
            Ok(command.run(scope?, &context)?.into())
        })
    }
}

#[cfg(test)]
mod tests {
    use clap::Args;
    use rstest::rstest;

    use super::*;
    use crate::command::Effect;
    use crate::command::scope::NoFlags;
    use crate::context::CliContext;
    use crate::error::{CliError, ErrorKind, classify};
    use crate::test_support::{context, quiet_terminal};
    use crate::ui::Outcome;

    struct Nowhere;

    impl Scope for Nowhere {
        type Flags = NoFlags;

        fn resolve(_: &ScopeFlags<'_>, _: NoFlags) -> anyhow::Result<Self> {
            Err(CliError::new(ErrorKind::NotFound, "Nowhere to work.").into())
        }

        fn project(&self) -> Option<String> {
            None
        }
    }

    #[derive(Args, Debug)]
    struct Look;

    impl Command for Look {
        const NAME: &'static str = "look";
        const EFFECT: Effect = Effect::Read;
        type Scope = Nowhere;
        type Output = Outcome;

        fn run(self, _: Nowhere, _: &CliContext) -> anyhow::Result<Outcome> {
            panic!("it ran without a scope")
        }
    }

    #[derive(Args, Debug)]
    struct Pair;

    impl Command for Pair {
        const NAME: &'static str = "pair";
        const EFFECT: Effect = Effect::Read;
        type Scope = Nowhere;
        type Output = Outcome;

        fn check(&self) -> Result<(), CliError> {
            Err(CliError::new(ErrorKind::Usage, "Those can't go together."))
        }

        fn run(self, _: Nowhere, _: &CliContext) -> anyhow::Result<Outcome> {
            panic!("it ran with arguments that can't go together")
        }
    }

    #[derive(Args, Debug)]
    struct Explain {
        help: bool,
    }

    impl Command for Explain {
        const NAME: &'static str = "explain";
        const EFFECT: Effect = Effect::Read;
        type Scope = Nowhere;
        type Output = Outcome;

        fn wants_help(&self) -> bool {
            self.help
        }

        fn help_command(
            &self,
            tracel: clap::Command,
            _: &Terminal,
        ) -> anyhow::Result<clap::Command> {
            Ok(tracel.about("Explained"))
        }

        fn run(self, _: Nowhere, _: &CliContext) -> anyhow::Result<Outcome> {
            panic!("it ran instead of explaining itself")
        }
    }

    #[rstest]
    #[case::asked(true)]
    #[case::not_asked(false)]
    fn given_a_command_when_asking_whether_it_wants_its_help_then_it_says_what_it_was_asked(
        #[case] asked: bool,
    ) {
        let invocation = Invocation::new(Explain { help: asked }, NoFlags);

        assert_eq!(invocation.wants_help(), asked);
    }

    #[test]
    fn given_a_command_that_prints_its_own_help_when_making_its_help_then_the_command_makes_it() {
        let invocation = Invocation::new(Explain { help: true }, NoFlags);

        let help = invocation
            .help_command(clap::Command::new("tracel"), &quiet_terminal())
            .unwrap();

        assert_eq!(help.get_about().unwrap().to_string(), "Explained");
    }

    #[test]
    fn given_arguments_that_cannot_go_together_and_no_scope_when_running_the_command_then_it_fails_with_the_usage_error()
     {
        let command = Invocation::new(Pair, NoFlags).prepare(&ScopeFlags::default());

        let error = command.run(context(&[])).err().unwrap();

        assert_eq!(classify(&error), ErrorKind::Usage);
    }

    #[test]
    fn given_a_scope_that_is_not_found_when_running_the_command_then_it_fails_with_that_error() {
        let command = Invocation::new(Look, NoFlags).prepare(&ScopeFlags::default());

        let error = command.run(context(&[])).err().unwrap();

        assert_eq!(classify(&error), ErrorKind::NotFound);
    }
}
