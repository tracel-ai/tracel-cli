//! The commands of `tracel`, in the order its help lists them, and how clap reads them.

#[cfg(test)]
mod docs_page;
mod list_commands;
#[cfg(test)]
mod skill_commands;

use std::ffi::OsString;

use clap::{ArgMatches, Command, FromArgMatches, Subcommand};

use self::list_commands::ListCommands;
use super::link::LinkWorkspace;
use super::login::LogIn;
use super::logout::LogOut;
use super::package::UploadCodeVersion;
use super::run::RunJob;
use super::unlink::UnlinkWorkspace;
use super::update::UpdateTracel;
use super::{agent, auth, datasets, experiments, jobs, metabolic, models, projects};
use crate::command::{Invocation, Tree};
use crate::context::{PlaceFlags, Remedies, Suggester};

/// `tracel`, the command line, with what the commands take beyond their definitions once
/// they know the arguments `arguments` it is started with.
pub fn extended(tracel: Command, arguments: &[OsString]) -> Command {
    tree().extend(tracel, arguments)
}

/// Write the commands that hints suggest, with the user's `place_flags`.
pub fn suggester(place_flags: PlaceFlags) -> Suggester {
    Suggester::new(place_flags, tree().paths(), |suggester| Remedies {
        log_in: suggester.console_command::<LogIn>(&[]),
        link: suggester.workspace_command::<LinkWorkspace>(&[]),
        relink: suggester.workspace_command::<LinkWorkspace>(&["--force"]),
        list_projects: suggester.console_command::<projects::ListProjects>(&[]),
        update: suggester.console_command::<UpdateTracel>(&[]),
    })
}

fn tree() -> Tree {
    Tree::default()
        .command::<RunJob>()
        .command::<UploadCodeVersion>()
        .command::<LogIn>()
        .command::<LogOut>()
        .group(auth::group())
        .group(experiments::group())
        .group(jobs::group())
        .command::<LinkWorkspace>()
        .command::<UnlinkWorkspace>()
        .group(projects::group())
        .group(models::group())
        .group(datasets::group())
        .group(metabolic::group())
        .group(agent::group())
        .command::<UpdateTracel>()
        .command::<ListCommands>()
}

impl Subcommand for Invocation {
    fn augment_subcommands(tracel: Command) -> Command {
        tracel.subcommands(tree().clap())
    }

    fn augment_subcommands_for_update(tracel: Command) -> Command {
        Self::augment_subcommands(tracel)
    }

    fn has_subcommand(name: &str) -> bool {
        tree().has(name)
    }
}

impl FromArgMatches for Invocation {
    fn from_arg_matches(matches: &ArgMatches) -> Result<Self, clap::Error> {
        Self::from_arg_matches_mut(&mut matches.clone())
    }

    fn from_arg_matches_mut(matches: &mut ArgMatches) -> Result<Self, clap::Error> {
        tree().parse(matches)
    }

    fn update_from_arg_matches(&mut self, matches: &ArgMatches) -> Result<(), clap::Error> {
        *self = Self::from_arg_matches(matches)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;
    use crate::command::{Declaration, Effect};

    fn takes(declaration: &Declaration, flag: &str) -> bool {
        declaration
            .arguments
            .iter()
            .any(|argument| argument.long.as_deref() == Some(flag))
    }

    /// List what `tracel <command> --help` would leave unexplained.
    fn unexplained(declaration: &Declaration) -> Vec<String> {
        let path = &declaration.path;
        let command = declaration.summary.is_empty().then(|| path.clone());
        let arguments = declaration
            .arguments
            .iter()
            .filter(|argument| argument.help.is_none())
            .map(|argument| format!("{path} <{}>", argument.name));
        command.into_iter().chain(arguments).collect()
    }

    /// Whether a command with this effect asks the user before it acts.
    fn asks_first(effect: Effect) -> bool {
        match effect {
            Effect::Read | Effect::Write => false,
            Effect::Spend | Effect::Disrupt | Effect::Destroy => true,
        }
    }

    #[test]
    fn given_the_tree_when_listing_its_commands_then_they_come_in_the_order_help_shows_them() {
        let names: Vec<String> = tree()
            .clap()
            .iter()
            .map(|command| command.get_name().to_string())
            .collect();

        assert_eq!(
            names,
            [
                "run",
                "package",
                "login",
                "logout",
                "auth",
                "experiments",
                "jobs",
                "link",
                "unlink",
                "projects",
                "models",
                "datasets",
                "metabolic",
                "agent",
                "update",
                "commands",
            ]
        );
    }

    #[test]
    fn given_the_tree_when_a_command_asks_first_then_it_and_no_other_takes_yes() {
        let wrong: Vec<String> = tree()
            .declarations()
            .filter(|command| takes(command, "yes") != asks_first(command.effect))
            .map(|command| command.path)
            .collect();

        assert!(wrong.is_empty(), "{wrong:?}");
    }

    #[test]
    fn given_the_tree_when_a_command_names_an_argument_then_no_flag_of_tracel_has_that_name() {
        let tracel = crate::cli::CliArgs::command();
        let global: Vec<&str> = tracel
            .get_arguments()
            .filter(|argument| argument.is_global_set())
            .map(|argument| argument.get_id().as_str())
            .collect();

        let clashing: Vec<String> = tree()
            .declarations()
            .flat_map(|command| {
                let path = command.path;
                command
                    .arguments
                    .into_iter()
                    .filter(|argument| global.contains(&argument.name.as_str()))
                    .map(move |argument| format!("{path} <{}>", argument.name))
            })
            .collect();

        assert!(clashing.is_empty(), "{clashing:?}");
    }

    #[test]
    fn given_the_tree_when_reading_what_commands_return_then_every_command_says_it() {
        let silent: Vec<String> = tree()
            .declarations()
            .filter(|command| command.returns.is_empty())
            .map(|command| command.path)
            .collect();

        assert!(silent.is_empty(), "{silent:?}");
    }

    #[test]
    fn given_the_tree_when_reading_its_help_then_every_command_and_argument_is_explained() {
        let unexplained: Vec<String> = tree()
            .declarations()
            .flat_map(|command| unexplained(&command))
            .collect();

        assert!(unexplained.is_empty(), "{unexplained:?}");
    }

    #[test]
    fn given_flags_that_say_where_to_work_when_writing_the_remedies_then_each_repeats_the_flags_it_works_with()
     {
        let flags =
            crate::test_support::parse(&["-C", "training", "--project", "alice/demo", "--dev"])
                .unwrap()
                .place_flags();

        let suggester = suggester(flags);

        let remedies = suggester.remedies();
        assert_eq!(remedies.log_in, "tracel login --dev");
        assert_eq!(remedies.link, "tracel link -C training --dev");
        assert_eq!(remedies.relink, "tracel link --force -C training --dev");
        assert_eq!(remedies.list_projects, "tracel projects list --dev");
        assert_eq!(remedies.update, "tracel update --dev");
    }
}
