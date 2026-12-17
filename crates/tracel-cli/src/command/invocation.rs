use std::fmt::{self, Debug};

use super::scope::Scope;
use super::{Command, ReadyCommand, ScopeFlags};
use crate::context::Suggester;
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

    /// The command whose long help it prints instead of running, made from `tracel`, the
    /// command line it is part of, when it was asked for its help.
    pub fn help(
        &self,
        tracel: &clap::Command,
        terminal: &Terminal,
        suggester: &Suggester,
    ) -> Option<anyhow::Result<clap::Command>> {
        self.0.help(tracel, terminal, suggester)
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

    fn help(
        &self,
        tracel: &clap::Command,
        terminal: &Terminal,
        suggester: &Suggester,
    ) -> Option<anyhow::Result<clap::Command>>;

    fn prepare(self: Box<Self>, global: &ScopeFlags<'_>) -> ReadyCommand;
}

impl<C: Command> ErasedCommand for Scoped<C> {
    fn layout(&self) -> Layout {
        self.command.layout()
    }

    fn help(
        &self,
        tracel: &clap::Command,
        terminal: &Terminal,
        suggester: &Suggester,
    ) -> Option<anyhow::Result<clap::Command>> {
        self.command.help(tracel, terminal, suggester)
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

    use super::*;
    use crate::command::Effect;
    use crate::command::scope::{NoFlags, ScopeKind};
    use crate::context::CliContext;
    use crate::error::{CliError, ErrorKind, classify};
    use crate::test_support::context;
    use crate::ui::Outcome;

    struct Nowhere;

    impl Scope for Nowhere {
        const KIND: ScopeKind = ScopeKind::Local;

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
        const RETURNS: &'static str = "Nothing.";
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
        const RETURNS: &'static str = "Nothing.";
        type Scope = Nowhere;
        type Output = Outcome;

        fn check(&self) -> Result<(), CliError> {
            Err(CliError::new(ErrorKind::Usage, "Those can't go together."))
        }

        fn run(self, _: Nowhere, _: &CliContext) -> anyhow::Result<Outcome> {
            panic!("it ran with arguments that can't go together")
        }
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
