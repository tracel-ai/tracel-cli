use clap::ArgMatches;

#[cfg(test)]
use super::Effect;
use super::{Command, Invocation};

/// A command of the tree, without its type.
pub struct Entry {
    name: &'static str,
    #[cfg(test)]
    effect: Effect,
    augment: fn(clap::Command) -> clap::Command,
    parse: fn(&mut ArgMatches) -> Result<Invocation, clap::Error>,
}

impl Entry {
    pub fn of<C: Command>() -> Self {
        Self {
            name: C::NAME,
            #[cfg(test)]
            effect: C::EFFECT,
            augment: C::augment_args,
            parse: |matches| C::from_arg_matches_mut(matches).map(Invocation::new),
        }
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Describe the command to clap, as a command of its own.
    pub fn clap(&self) -> clap::Command {
        self.add_arguments(clap::Command::new(self.name))
    }

    /// Add the command's arguments to `command`, for a command that is the one of a group.
    pub fn add_arguments(&self, command: clap::Command) -> clap::Command {
        (self.augment)(command)
    }

    /// Read the command from `matches`, those of its own arguments.
    pub fn parse(&self, matches: &mut ArgMatches) -> Result<Invocation, clap::Error> {
        (self.parse)(matches)
    }

    #[cfg(test)]
    pub fn effect(&self) -> Effect {
        self.effect
    }
}
