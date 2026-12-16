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
    alias: Option<&'static str>,
    /// The command that a bare `tracel <noun>` runs, when it runs one.
    bare: Option<AnyCommand>,
    entries: Vec<Entry>,
}

impl Group {
    pub fn new(name: &'static str, about: &'static str) -> Self {
        Self {
            name,
            about,
            alias: None,
            bare: None,
            entries: Vec::new(),
        }
    }

    /// Answer to a shorter name too, which help shows beside the name. Clap names the
    /// group it chose by its own name, so parsing doesn't see the alias.
    pub fn alias(mut self, alias: &'static str) -> Self {
        self.alias = Some(alias);
        self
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

    /// Run `C` for a bare `tracel <noun>`, instead of showing the group's help. Its arguments
    /// are the group's, and its name is not a command of the group. No such command takes
    /// arguments yet: the first to do so decides how they sit beside the subcommands.
    pub fn bare<C: Command>(mut self) -> Self {
        self.bare = Some(AnyCommand::of::<C>());
        self
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Describe the group and its commands to clap.
    pub fn clap(&self) -> clap::Command {
        let group = clap::Command::new(self.name);
        let group = match &self.bare {
            Some(bare) => bare.add_arguments(group),
            None => group.subcommand_required(true).arg_required_else_help(true),
        };
        group
            .about(self.about)
            .visible_alias(self.alias)
            .subcommands(self.entries.iter().map(Entry::clap))
    }

    /// Let the commands of the group take, into `group`, its clap definition, what `line`
    /// holds beyond their definitions.
    pub fn extend(&self, group: clap::Command, line: &CommandLine<'_>) -> clap::Command {
        let group = match &self.bare {
            Some(bare) => bare.extend(group, line),
            None => group,
        };
        self.entries.iter().fold(group, |group, entry| {
            group.mut_subcommand(entry.name(), |command| entry.extend(command, line))
        })
    }

    /// The words that run each command of the group, by the command's type.
    pub fn paths(&self) -> impl Iterator<Item = (TypeId, Vec<&'static str>)> + '_ {
        let bare = self.bare.iter().map(|bare| (bare.id(), vec![self.name]));
        let entries = self
            .entries
            .iter()
            .flat_map(Entry::paths)
            .map(|(id, words)| (id, [vec![self.name], words].concat()));
        bare.chain(entries)
    }

    /// Read the command that `matches`, those of the group, chose.
    pub fn parse(&self, matches: &mut ArgMatches) -> Result<Invocation, clap::Error> {
        let Some((name, mut matches)) = matches.remove_subcommand() else {
            return self
                .bare
                .as_ref()
                .ok_or_else(|| clap::Error::new(ErrorKind::MissingSubcommand))?
                .parse(matches);
        };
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
        let bare = self
            .bare
            .iter()
            .map(|bare| (self.name.to_string(), self.clap(), bare.effect()));
        let entries = self
            .entries
            .iter()
            .flat_map(Entry::declarations)
            .map(|(path, clap, effect)| (format!("{} {path}", self.name), clap, effect));
        bare.chain(entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Paths;
    use crate::command::sample::{Greet, Hum, Sing};
    use crate::ui::Layout;

    fn voice() -> Group {
        Group::new("voice", "Use your voice")
            .bare::<Hum>()
            .command::<Greet>()
            .command::<Sing>()
    }

    fn choir() -> Group {
        Group::new("voice", "Use your voice")
            .command::<Greet>()
            .group(Group::new("choir", "Sing together").command::<Sing>())
    }

    #[test]
    fn given_a_group_with_an_alias_when_parsing_a_command_named_by_it_then_it_is_that_command() {
        let tree = clap::Command::new("sample").subcommand(voice().alias("vo").clap());
        let mut matches = tree
            .try_get_matches_from(["sample", "vo", "sing", "lullaby"])
            .unwrap();
        let (name, mut group_matches) = matches.remove_subcommand().unwrap();

        let layout = voice().parse(&mut group_matches).unwrap().layout();

        assert_eq!(name, "voice");
        assert!(matches!(layout, Layout::Flow(what) if what == "Sing lullaby"));
    }

    #[test]
    fn given_a_group_of_commands_when_parsing_one_then_it_is_that_one_with_its_arguments() {
        let group = voice();
        let mut matches = group.clap().get_matches_from(["voice", "sing", "lullaby"]);

        let layout = group.parse(&mut matches).unwrap().layout();

        assert!(matches!(layout, Layout::Flow(what) if what == "Sing lullaby"));
    }

    #[test]
    fn given_a_group_with_a_bare_command_when_naming_only_the_group_then_the_bare_command_runs() {
        let group = voice();
        let mut matches = group.clap().get_matches_from(["voice"]);

        let layout = group.parse(&mut matches).unwrap().layout();

        assert!(matches!(layout, Layout::Flow(what) if what == "Hum"));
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

    #[test]
    fn given_a_group_that_runs_bare_when_listing_its_paths_then_its_name_runs_the_bare_command() {
        let paths: Paths = voice().paths().collect();

        assert_eq!(paths.by_command[&TypeId::of::<Hum>()], ["voice"]);
    }
}
