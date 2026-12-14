//! The commands that declare themselves, and how clap reads them beside the `Commands`
//! enum, which lists the others.

use clap::error::ErrorKind;
use clap::{ArgMatches, Command, FromArgMatches, Subcommand};

use super::{datasets, jobs};
use crate::command::{Group, Invocation};

/// The order `tracel --help` lists the commands in, while only some are in the tree.
const HELP_ORDER: [&str; 14] = [
    "run",
    "package",
    "login",
    "logout",
    "auth",
    "experiments",
    "jobs",
    "init",
    "unlink",
    "me",
    "project",
    "models",
    "artifacts",
    "datasets",
];

fn groups() -> Vec<Group> {
    vec![jobs::group(), datasets::group()]
}

fn in_help_order(tracel: Command) -> Command {
    HELP_ORDER
        .iter()
        .enumerate()
        .fold(tracel, |tracel, (place, name)| {
            tracel.mut_subcommand(name, |command| command.display_order(place))
        })
}

fn find_group(name: &str) -> Option<Group> {
    groups().into_iter().find(|group| group.name() == name)
}

impl Subcommand for Invocation {
    fn augment_subcommands(tracel: Command) -> Command {
        in_help_order(tracel.subcommands(groups().iter().map(Group::clap)))
    }

    fn augment_subcommands_for_update(tracel: Command) -> Command {
        Self::augment_subcommands(tracel)
    }

    fn has_subcommand(name: &str) -> bool {
        find_group(name).is_some()
    }
}

impl FromArgMatches for Invocation {
    fn from_arg_matches(matches: &ArgMatches) -> Result<Self, clap::Error> {
        Self::from_arg_matches_mut(&mut matches.clone())
    }

    fn from_arg_matches_mut(matches: &mut ArgMatches) -> Result<Self, clap::Error> {
        let (name, mut matches) = matches
            .remove_subcommand()
            .ok_or_else(|| clap::Error::new(ErrorKind::MissingSubcommand))?;
        find_group(&name)
            .ok_or_else(|| clap::Error::new(ErrorKind::InvalidSubcommand))?
            .parse(&mut matches)
    }

    fn update_from_arg_matches(&mut self, matches: &ArgMatches) -> Result<(), clap::Error> {
        *self = Self::from_arg_matches(matches)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Effect;

    /// A command of the tree, as its type declares it.
    struct Declared {
        path: String,
        clap: Command,
        effect: Effect,
    }

    impl Declared {
        fn takes(&self, flag: &str) -> bool {
            self.clap
                .get_arguments()
                .any(|argument| argument.get_long() == Some(flag))
        }

        /// List what `tracel <command> --help` would leave unexplained.
        fn unexplained(&self) -> Vec<String> {
            let command = self.clap.get_about().is_none().then(|| self.path.clone());
            let arguments = self
                .clap
                .get_arguments()
                .filter(|argument| argument.get_help().is_none())
                .map(|argument| format!("{} <{}>", self.path, argument.get_id()));
            command.into_iter().chain(arguments).collect()
        }
    }

    fn tree() -> Vec<Declared> {
        groups().iter().flat_map(declared).collect()
    }

    fn declared(group: &Group) -> Vec<Declared> {
        group
            .declarations()
            .map(|(clap, effect)| Declared {
                path: format!("{} {}", group.name(), clap.get_name()),
                clap,
                effect,
            })
            .collect()
    }

    /// Whether a command with this effect asks the user before it acts.
    fn asks_first(effect: Effect) -> bool {
        match effect {
            Effect::Read => false,
            Effect::Destroy => true,
        }
    }

    #[test]
    fn given_the_tree_when_a_command_asks_first_then_it_and_no_other_takes_yes() {
        let wrong: Vec<String> = tree()
            .into_iter()
            .filter(|command| command.takes("yes") != asks_first(command.effect))
            .map(|command| command.path)
            .collect();

        assert!(wrong.is_empty(), "{wrong:?}");
    }

    #[test]
    fn given_the_tree_when_reading_its_help_then_every_command_and_argument_is_explained() {
        let unexplained: Vec<String> = tree().iter().flat_map(Declared::unexplained).collect();

        assert!(unexplained.is_empty(), "{unexplained:?}");
    }
}
