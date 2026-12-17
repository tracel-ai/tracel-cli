use std::any::TypeId;

use clap::ArgMatches;

use super::any_command::AnyCommand;
use super::{CommandLine, Declaration, Group, Invocation};

/// What a group lists: a command, or a group of its own, such as `models alias`.
pub enum Entry {
    Command(AnyCommand),
    Group(Group),
}

impl Entry {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Command(command) => command.name(),
            Self::Group(group) => group.name(),
        }
    }

    /// Describe the entry to clap, as a command of its own.
    pub fn clap(&self) -> clap::Command {
        match self {
            Self::Command(command) => command.clap(),
            Self::Group(group) => group.clap(),
        }
    }

    /// Let the entry's commands take, into `command`, its clap definition, what `line` holds
    /// beyond their definitions.
    pub fn extend(&self, command: clap::Command, line: &CommandLine<'_>) -> clap::Command {
        match self {
            Self::Command(entry) => entry.extend(command, line),
            Self::Group(group) => group.extend(command, line),
        }
    }

    /// The words that run each command of the entry, from the group that lists it, by the
    /// command's type.
    pub fn paths(&self) -> Vec<(TypeId, Vec<&'static str>)> {
        match self {
            Self::Command(command) => vec![(command.id(), vec![command.name()])],
            Self::Group(group) => group.paths().collect(),
        }
    }

    /// What each command of the entry declares, by the words that reach it from the group
    /// that lists it.
    pub fn declarations(&self) -> Vec<Declaration> {
        match self {
            Self::Command(command) => vec![command.declaration()],
            Self::Group(group) => group.declarations().collect(),
        }
    }

    /// Read the command that `matches`, those of the entry, chose.
    pub fn parse(&self, matches: &mut ArgMatches) -> Result<Invocation, clap::Error> {
        match self {
            Self::Command(command) => command.parse(matches),
            Self::Group(group) => group.parse(matches),
        }
    }
}
