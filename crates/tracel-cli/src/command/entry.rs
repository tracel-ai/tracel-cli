#[cfg(test)]
use super::Effect;
use super::any_command::AnyCommand;
use super::{CommandLine, Group, Invocation};
use clap::ArgMatches;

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

    /// Read the command that `matches`, those of the entry, chose.
    pub fn parse(&self, matches: &mut ArgMatches) -> Result<Invocation, clap::Error> {
        match self {
            Self::Command(command) => command.parse(matches),
            Self::Group(group) => group.parse(matches),
        }
    }
}

#[cfg(test)]
impl Entry {
    /// Describe each command to clap, by the words that reach it from the group that lists
    /// it, with the effect it declares.
    pub fn declarations(&self) -> Vec<(String, clap::Command, Effect)> {
        match self {
            Self::Command(command) => vec![command.declaration()],
            Self::Group(group) => group.declarations().collect(),
        }
    }
}
