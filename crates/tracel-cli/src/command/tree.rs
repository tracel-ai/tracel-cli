use clap::ArgMatches;
use clap::error::ErrorKind;

#[cfg(test)]
use super::Effect;
use super::entry::Entry;
use super::{Command, Group, Invocation};

/// What `tracel` runs: commands of one word, such as `tracel login`, and the groups of
/// commands under a noun, such as `tracel datasets`.
#[derive(Default)]
pub struct Tree {
    commands: Vec<Entry>,
    groups: Vec<Group>,
}

impl Tree {
    /// Add the command `C`, which stands alone under `tracel`.
    pub fn command<C: Command>(mut self) -> Self {
        self.commands.push(Entry::of::<C>());
        self
    }

    pub fn group(mut self, group: Group) -> Self {
        self.groups.push(group);
        self
    }

    /// Describe the commands and the groups to clap.
    pub fn clap(&self) -> Vec<clap::Command> {
        let commands = self.commands.iter().map(Entry::clap);
        let groups = self.groups.iter().map(Group::clap);
        commands.chain(groups).collect()
    }

    /// Whether `name` is a command or a group of the tree.
    pub fn has(&self, name: &str) -> bool {
        self.commands.iter().any(|entry| entry.name() == name)
            || self.groups.iter().any(|group| group.name() == name)
    }

    /// Read the command that `matches`, those of `tracel`, chose.
    pub fn parse(&self, matches: &mut ArgMatches) -> Result<Invocation, clap::Error> {
        let (name, mut matches) = matches
            .remove_subcommand()
            .ok_or_else(|| clap::Error::new(ErrorKind::MissingSubcommand))?;
        if let Some(entry) = self.commands.iter().find(|entry| entry.name() == name) {
            return entry.parse(&mut matches);
        }
        self.groups
            .iter()
            .find(|group| group.name() == name)
            .ok_or_else(|| clap::Error::new(ErrorKind::InvalidSubcommand))?
            .parse(&mut matches)
    }
}

#[cfg(test)]
impl Tree {
    /// Describe each command to clap, by the path that runs it, with the effect it declares.
    pub fn declarations(&self) -> impl Iterator<Item = (String, clap::Command, Effect)> {
        let commands = self
            .commands
            .iter()
            .map(|entry| (entry.name().to_string(), entry.clap(), entry.effect()));
        commands.chain(self.groups.iter().flat_map(Group::declarations))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::sample::{Greet, Sing};
    use crate::ui::Layout;

    fn tracel() -> (Tree, clap::Command) {
        let tree = Tree::default()
            .command::<Greet>()
            .group(Group::new("voice", "Use your voice").command::<Sing>());
        let tracel = clap::Command::new("tracel").subcommands(tree.clap());
        (tree, tracel)
    }

    #[test]
    fn given_a_command_that_stands_alone_when_parsing_it_then_it_is_that_command() {
        let (tree, tracel) = tracel();
        let mut matches = tracel.get_matches_from(["tracel", "greet"]);

        let layout = tree.parse(&mut matches).unwrap().layout();

        assert!(matches!(layout, Layout::Flow(what) if what == "Greet"));
    }

    #[test]
    fn given_a_command_in_a_group_when_parsing_it_then_it_is_that_command() {
        let (tree, tracel) = tracel();
        let mut matches = tracel.get_matches_from(["tracel", "voice", "sing", "lullaby"]);

        let layout = tree.parse(&mut matches).unwrap().layout();

        assert!(matches!(layout, Layout::Flow(what) if what == "Sing lullaby"));
    }
}
