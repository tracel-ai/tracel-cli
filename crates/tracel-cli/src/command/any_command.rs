use std::any::TypeId;

use clap::{ArgMatches, Args, FromArgMatches};

#[cfg(test)]
use super::Effect;
use super::scope::Scope;
use super::{Command, CommandLine, Invocation};

/// A command of the tree, without its type.
pub struct AnyCommand {
    id: TypeId,
    name: &'static str,
    #[cfg(test)]
    effect: Effect,
    augment: fn(clap::Command) -> clap::Command,
    extend: fn(clap::Command, &CommandLine<'_>) -> clap::Command,
    parse: fn(&mut ArgMatches) -> Result<Invocation, clap::Error>,
}

impl AnyCommand {
    /// `C` without its type, which takes its arguments and the flags of its scope.
    pub fn of<C: Command>() -> Self {
        Self {
            id: TypeId::of::<C>(),
            name: C::NAME,
            #[cfg(test)]
            effect: C::EFFECT,
            augment: |command| {
                C::augment_args(<<C::Scope as Scope>::Flags as Args>::augment_args(command))
            },
            extend: C::extend,
            parse: |matches| {
                let command = C::from_arg_matches_mut(matches)?;
                let flags =
                    <<C::Scope as Scope>::Flags as FromArgMatches>::from_arg_matches_mut(matches)?;
                Ok(Invocation::new(command, flags))
            },
        }
    }

    /// The type of the command, which says which one it is.
    pub fn id(&self) -> TypeId {
        self.id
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

    /// Let the command take, into `command`, what `line` holds beyond its definition.
    pub fn extend(&self, command: clap::Command, line: &CommandLine<'_>) -> clap::Command {
        (self.extend)(command, line)
    }

    /// Read the command from `matches`, those of its own arguments.
    pub fn parse(&self, matches: &mut ArgMatches) -> Result<Invocation, clap::Error> {
        (self.parse)(matches)
    }

    #[cfg(test)]
    pub fn effect(&self) -> Effect {
        self.effect
    }

    /// Describe the command to clap, by its name, with the effect it declares.
    #[cfg(test)]
    pub fn declaration(&self) -> (String, clap::Command, Effect) {
        (self.name.to_string(), self.clap(), self.effect)
    }
}
