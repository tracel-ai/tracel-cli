use clap::ArgMatches;
use clap::error::ErrorKind;

#[cfg(test)]
use super::Effect;
use super::entry::Entry;
use super::{Command, Invocation};

/// The commands under one noun, such as `tracel datasets`.
pub struct Group {
    name: &'static str,
    about: &'static str,
    /// The command that a bare `tracel <noun>` runs, when it runs one.
    bare: Option<Entry>,
    entries: Vec<Entry>,
}

impl Group {
    pub fn new(name: &'static str, about: &'static str) -> Self {
        Self {
            name,
            about,
            bare: None,
            entries: Vec::new(),
        }
    }

    /// Add the command `C`, shown after those already there.
    pub fn command<C: Command>(mut self) -> Self {
        self.entries.push(Entry::of::<C>());
        self
    }

    /// Run `C` for a bare `tracel <noun>`, instead of showing the group's help. Its arguments
    /// are the group's, and its name is not a command of the group.
    pub fn bare<C: Command>(mut self) -> Self {
        self.bare = Some(Entry::of::<C>());
        self
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Describe the group and its commands to clap.
    pub fn clap(&self) -> clap::Command {
        let group = clap::Command::new(self.name);
        let group = match &self.bare {
            Some(bare) => running_bare(group, bare),
            None => group.subcommand_required(true).arg_required_else_help(true),
        };
        group
            .about(self.about)
            .subcommands(self.entries.iter().map(Entry::clap))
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

/// `group`, which runs `bare` when no command of the group is named.
fn running_bare(group: clap::Command, bare: &Entry) -> clap::Command {
    let group = bare.add_arguments(group);
    let takes_arguments = group.get_arguments().next().is_some();
    group.args_conflicts_with_subcommands(takes_arguments)
}

#[cfg(test)]
impl Group {
    /// Describe each command to clap, by the path that runs it, with the effect it declares.
    pub fn declarations(&self) -> impl Iterator<Item = (String, clap::Command, Effect)> {
        let bare = self
            .bare
            .iter()
            .map(|entry| (self.name.to_string(), self.clap(), entry.effect()));
        let entries = self.entries.iter().map(|entry| {
            (
                format!("{} {}", self.name, entry.name()),
                entry.clap(),
                entry.effect(),
            )
        });
        bare.chain(entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::sample::{Greet, Hum, Sing};
    use crate::ui::Layout;

    fn voice() -> Group {
        Group::new("voice", "Use your voice")
            .bare::<Hum>()
            .command::<Greet>()
            .command::<Sing>()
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
}
