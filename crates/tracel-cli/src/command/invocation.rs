use std::fmt::Debug;

use super::scope::Scope;
use super::{Command, ReadyCommand, ScopeFlags};
use crate::ui::Layout;

/// A command with the arguments it was given, whatever its type.
#[derive(Debug)]
pub struct Invocation(Box<dyn ErasedCommand>);

impl Invocation {
    pub fn new(command: impl Command) -> Self {
        Self(Box::new(command))
    }

    /// How it shows on a terminal.
    pub fn layout(&self) -> Layout {
        self.0.layout()
    }

    /// Find where it works, given the flags that say so. When that fails, the command
    /// fails with the error once it runs, so it is reported as any other.
    pub fn prepare(self, flags: &ScopeFlags<'_>) -> ReadyCommand {
        self.0.prepare(flags)
    }
}

/// A [`Command`] without its associated types, so any of them fits in an [`Invocation`].
trait ErasedCommand: Debug {
    fn layout(&self) -> Layout;

    fn prepare(self: Box<Self>, flags: &ScopeFlags<'_>) -> ReadyCommand;
}

impl<C: Command> ErasedCommand for C {
    fn layout(&self) -> Layout {
        Command::layout(self)
    }

    fn prepare(self: Box<Self>, flags: &ScopeFlags<'_>) -> ReadyCommand {
        let scope = C::Scope::resolve(flags);
        let project = scope.as_ref().ok().and_then(Scope::project);
        ReadyCommand::new(project, move |context| {
            Ok(self.run(scope?, &context)?.into())
        })
    }
}

#[cfg(test)]
mod tests {
    use clap::Args;

    use super::*;
    use crate::command::Effect;
    use crate::context::CliContext;
    use crate::error::{CliError, ErrorKind, classify};
    use crate::test_support::context;
    use crate::ui::Outcome;

    struct Nowhere;

    impl Scope for Nowhere {
        fn resolve(_: &ScopeFlags<'_>) -> anyhow::Result<Self> {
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

    #[test]
    fn given_a_scope_that_is_not_found_when_running_the_command_then_it_fails_with_that_error() {
        let command = Invocation::new(Look).prepare(&ScopeFlags::default());

        let error = command.run(context(&[])).err().unwrap();

        assert_eq!(classify(&error), ErrorKind::NotFound);
    }
}
