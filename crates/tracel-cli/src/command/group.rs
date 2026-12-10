use clap::ArgMatches;
use clap::error::ErrorKind;

#[cfg(test)]
use super::Effect;
use super::{Command, Invocation};

/// The commands under one noun, such as `tracel datasets`.
pub struct Group {
    name: &'static str,
    about: &'static str,
    entries: Vec<Entry>,
}

/// A command of a group, without its type.
struct Entry {
    name: &'static str,
    #[cfg(test)]
    effect: Effect,
    clap: fn() -> clap::Command,
    parse: fn(&mut ArgMatches) -> Result<Invocation, clap::Error>,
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
        self.entries.push(Entry {
            name: C::NAME,
            #[cfg(test)]
            effect: C::EFFECT,
            clap: || C::augment_args(clap::Command::new(C::NAME)),
            parse: |matches| C::from_arg_matches_mut(matches).map(Invocation::new),
        });
        self
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Describe the group and its commands to clap.
    pub fn clap(&self) -> clap::Command {
        clap::Command::new(self.name)
            .about(self.about)
            .subcommand_required(true)
            .arg_required_else_help(true)
            .subcommands(self.entries.iter().map(|entry| (entry.clap)()))
    }

    /// Read the command that `matches`, those of the group, chose.
    pub fn parse(&self, matches: &mut ArgMatches) -> Result<Invocation, clap::Error> {
        let (name, mut matches) = matches
            .remove_subcommand()
            .ok_or_else(|| clap::Error::new(ErrorKind::MissingSubcommand))?;
        let entry = self
            .entries
            .iter()
            .find(|entry| entry.name == name)
            .ok_or_else(|| clap::Error::new(ErrorKind::InvalidSubcommand))?;
        (entry.parse)(&mut matches)
    }
}

#[cfg(test)]
impl Group {
    /// Describe each command to clap, with the effect it declares.
    pub fn declarations(&self) -> impl Iterator<Item = (clap::Command, Effect)> {
        self.entries
            .iter()
            .map(|entry| ((entry.clap)(), entry.effect))
    }
}

#[cfg(test)]
mod tests {
    use clap::Args;

    use super::*;
    use crate::command::Project;
    use crate::context::CliContext;
    use crate::ui::{Layout, Outcome};

    #[derive(Args, Debug)]
    struct Greet;

    impl Command for Greet {
        const NAME: &'static str = "greet";
        const EFFECT: Effect = Effect::Read;
        type Scope = Project;
        type Output = Outcome;

        fn run(self, _: Project, _: &CliContext) -> anyhow::Result<Outcome> {
            Ok(Outcome::streamed())
        }
    }

    #[derive(Args, Debug)]
    struct Sing {
        song: String,
    }

    impl Command for Sing {
        const NAME: &'static str = "sing";
        const EFFECT: Effect = Effect::Read;
        type Scope = Project;
        type Output = Outcome;

        fn layout(&self) -> Layout {
            Layout::flow(format!("Sing {}", self.song))
        }

        fn run(self, _: Project, _: &CliContext) -> anyhow::Result<Outcome> {
            Ok(Outcome::streamed())
        }
    }

    #[test]
    fn given_a_group_of_commands_when_parsing_one_then_it_is_that_one_with_its_arguments() {
        let group = Group::new("voice", "Use your voice")
            .command::<Greet>()
            .command::<Sing>();
        let mut matches = group.clap().get_matches_from(["voice", "sing", "lullaby"]);

        let layout = group.parse(&mut matches).unwrap().layout();

        assert!(matches!(layout, Layout::Flow(what) if what == "Sing lullaby"));
    }
}
