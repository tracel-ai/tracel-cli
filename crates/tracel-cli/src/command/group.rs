use std::any::TypeId;

use clap::ArgMatches;
use clap::error::ErrorKind;

#[cfg(test)]
use super::Effect;
use super::any_command::AnyCommand;
use super::entry::Entry;
use super::{Command, CommandLine, Invocation};

/// The commands under one noun, such as `tracel datasets`.
pub struct Group {
    name: &'static str,
    about: &'static str,
    entries: Vec<Entry>,
}

impl Group {
    pub fn new(name: &'static str, about: &'static str) -> Self {
        Self {
            name,
            about,
            entries: Vec::new(),
        }
    }

    /// Add the command `C`, shown after those already there.
    pub fn command<C: Command>(mut self) -> Self {
        self.entries.push(Entry::Command(AnyCommand::of::<C>()));
        self
    }

    /// Add `group`, whose commands go one noun deeper, shown after those already there.
    pub fn group(mut self, group: Group) -> Self {
        self.entries.push(Entry::Group(group));
        self
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Describe the group and its commands to clap.
    pub fn clap(&self) -> clap::Command {
        clap::Command::new(self.name)
            .subcommand_required(true)
            .arg_required_else_help(true)
            .about(self.about)
            .subcommands(self.entries.iter().map(Entry::clap))
    }

    /// Let the commands of the group take, into `group`, its clap definition, what `line`
    /// holds beyond their definitions.
    pub fn extend(&self, group: clap::Command, line: &CommandLine<'_>) -> clap::Command {
        self.entries.iter().fold(group, |group, entry| {
            group.mut_subcommand(entry.name(), |command| entry.extend(command, line))
        })
    }

    /// The words that run each command of the group, by the command's type.
    pub fn paths(&self) -> impl Iterator<Item = (TypeId, Vec<&'static str>)> + '_ {
        self.entries
            .iter()
            .flat_map(Entry::paths)
            .map(|(id, words)| (id, [vec![self.name], words].concat()))
    }

    /// Read the command that `matches`, those of the group, chose.
    pub fn parse(&self, matches: &mut ArgMatches) -> Result<Invocation, clap::Error> {
        let (name, mut matches) = matches
            .remove_subcommand()
            .ok_or_else(|| clap::Error::new(ErrorKind::MissingSubcommand))?;
        let entry = self
            .entries
            .iter()
            .find(|entry| entry.name() == name)
            .ok_or_else(|| clap::Error::new(ErrorKind::InvalidSubcommand))?;
        entry.parse(&mut matches)
    }
}

#[cfg(test)]
impl Group {
    /// Describe each command to clap, by the path that runs it, with the effect it declares.
    pub fn declarations(&self) -> impl Iterator<Item = (String, clap::Command, Effect)> {
        self.entries
            .iter()
            .flat_map(Entry::declarations)
            .map(|(path, clap, effect)| (format!("{} {path}", self.name), clap, effect))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::sample::{Greet, Sing};
    use crate::ui::Layout;

    fn voice() -> Group {
        Group::new("voice", "Use your voice")
            .command::<Greet>()
            .command::<Sing>()
    }

    fn choir() -> Group {
        Group::new("voice", "Use your voice")
            .command::<Greet>()
            .group(Group::new("choir", "Sing together").command::<Sing>())
    }

    #[test]
    fn given_a_group_of_commands_when_parsing_one_then_it_is_that_one_with_its_arguments() {
        let group = voice();
        let mut matches = group.clap().get_matches_from(["voice", "sing", "lullaby"]);

        let layout = group.parse(&mut matches).unwrap().layout();

        assert!(matches!(layout, Layout::Flow(what) if what == "Sing lullaby"));
    }

    #[test]
    fn given_a_group_in_a_group_when_parsing_one_of_its_commands_then_it_is_that_one() {
        let group = choir();
        let mut matches = group
            .clap()
            .get_matches_from(["voice", "choir", "sing", "carol"]);

        let layout = group.parse(&mut matches).unwrap().layout();

        assert!(matches!(layout, Layout::Flow(what) if what == "Sing carol"));
    }

    #[test]
    fn given_a_group_in_a_group_when_declaring_its_commands_then_each_comes_with_all_its_words() {
        let paths: Vec<String> = choir().declarations().map(|(path, _, _)| path).collect();

        assert_eq!(paths, ["voice greet", "voice choir sing"]);
    }
}
