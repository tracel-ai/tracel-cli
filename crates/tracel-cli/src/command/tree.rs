use std::ffi::OsString;

use clap::ArgMatches;
use clap::error::ErrorKind;

use super::any_command::AnyCommand;
use super::entry::Entry;
use super::{Command, CommandLine, Declaration, Group, Invocation, Paths};

/// What `tracel` runs: commands of one word, such as `tracel login`, and the groups of
/// commands under a noun, such as `tracel datasets`, in the order help lists them.
#[derive(Default)]
pub struct Tree {
    entries: Vec<Entry>,
}

impl Tree {
    /// Add the command `C`, which stands alone under `tracel`, shown after those already there.
    pub fn command<C: Command>(mut self) -> Self {
        self.entries.push(Entry::Command(AnyCommand::of::<C>()));
        self
    }

    /// Add `group`, shown after those already there.
    pub fn group(mut self, group: Group) -> Self {
        self.entries.push(Entry::Group(group));
        self
    }

    /// Describe the commands and the groups to clap.
    pub fn clap(&self) -> Vec<clap::Command> {
        self.entries.iter().map(Entry::clap).collect()
    }

    /// Let each command take, into `tracel`, the command line it is part of, what the
    /// arguments `arguments` hold beyond its definition.
    pub fn extend(&self, tracel: clap::Command, arguments: &[OsString]) -> clap::Command {
        let global: Vec<clap::Arg> = tracel
            .get_arguments()
            .filter(|argument| argument.is_global_set())
            .cloned()
            .collect();
        let line = CommandLine {
            arguments,
            global: &global,
        };
        self.entries.iter().fold(tracel, |tracel, entry| {
            tracel.mut_subcommand(entry.name(), |command| entry.extend(command, &line))
        })
    }

    /// The words that run each command of the tree.
    pub fn paths(&self) -> Paths {
        self.entries.iter().flat_map(Entry::paths).collect()
    }

    /// What each command of the tree declares, by the path that runs it, hidden ones too.
    pub fn declarations(&self) -> impl Iterator<Item = Declaration> + '_ {
        self.entries.iter().flat_map(Entry::declarations)
    }

    /// What each command of the tree declares that its help shows, by the path that runs it.
    pub fn listed(&self) -> impl Iterator<Item = Declaration> + '_ {
        self.declarations().filter(Declaration::is_listed)
    }

    /// Whether `name` is a command or a group of the tree.
    pub fn has(&self, name: &str) -> bool {
        self.entries.iter().any(|entry| entry.name() == name)
    }

    /// Read the command that `matches`, those of `tracel`, chose.
    pub fn parse(&self, matches: &mut ArgMatches) -> Result<Invocation, clap::Error> {
        let (name, mut matches) = matches
            .remove_subcommand()
            .ok_or_else(|| clap::Error::new(ErrorKind::MissingSubcommand))?;
        self.entries
            .iter()
            .find(|entry| entry.name() == name)
            .ok_or_else(|| clap::Error::new(ErrorKind::InvalidSubcommand))?
            .parse(&mut matches)
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::command::ScopeFlags;
    use crate::command::sample::{Echo, Greet, Hum, Rehearse, Sing};
    use crate::ui::Layout;

    fn tracel() -> (Tree, clap::Command) {
        let tree = Tree::default()
            .command::<Greet>()
            .command::<Rehearse>()
            .group(Group::new("voice", "Use your voice").command::<Sing>());
        let tracel = clap::Command::new("tracel").subcommands(tree.clap());
        (tree, tracel)
    }

    #[test]
    fn given_commands_and_groups_added_in_turn_when_describing_the_tree_then_clap_lists_them_in_that_order()
     {
        let tree = Tree::default()
            .command::<Greet>()
            .group(Group::new("voice", "Use your voice").command::<Sing>())
            .command::<Rehearse>();

        let names: Vec<String> = tree
            .clap()
            .iter()
            .map(|command| command.get_name().to_string())
            .collect();

        assert_eq!(names, ["greet", "voice", "rehearse"]);
    }

    fn takes_heard(tracel: &clap::Command, path: &[&str]) -> bool {
        let command = path.iter().fold(tracel, |command, name| {
            command.find_subcommand(name).unwrap()
        });
        command
            .get_arguments()
            .any(|argument| argument.get_long() == Some("heard"))
    }

    #[test]
    fn given_a_command_line_that_holds_what_a_command_takes_when_extending_the_tree_then_that_command_takes_it_wherever_it_is_listed()
     {
        let tree = Tree::default()
            .command::<Greet>()
            .command::<Echo>()
            .group(Group::new("voice", "Use your voice").command::<Echo>());
        let tracel = clap::Command::new("tracel").subcommands(tree.clap());
        let line: Vec<OsString> = ["tracel", "echo", "--heard"].map(OsString::from).into();

        let tracel = tree.extend(tracel, &line);

        assert!(takes_heard(&tracel, &["echo"]));
        assert!(takes_heard(&tracel, &["voice", "echo"]));
        assert!(!takes_heard(&tracel, &["greet"]));
    }

    #[test]
    fn given_a_flag_every_command_takes_when_extending_the_tree_then_the_commands_are_told_it_is_taken()
     {
        let tree = Tree::default().command::<Echo>();
        let global = clap::Arg::new("heard").long("heard").global(true);
        let tracel = clap::Command::new("tracel")
            .arg(global)
            .subcommands(tree.clap());
        let line: Vec<OsString> = ["tracel", "echo", "--heard"].map(OsString::from).into();

        let tracel = tree.extend(tracel, &line);

        assert!(!takes_heard(&tracel, &["echo"]));
    }

    #[test]
    fn given_a_command_that_stands_alone_when_parsing_it_then_it_is_that_command() {
        let (tree, tracel) = tracel();
        let mut matches = tracel.get_matches_from(["tracel", "greet"]);

        let layout = tree.parse(&mut matches).unwrap().layout();

        assert!(matches!(layout, Layout::Flow(what) if what == "Greet"));
    }

    #[test]
    fn given_a_scope_with_a_flag_of_its_own_when_describing_the_tree_then_only_its_commands_take_it()
     {
        let (tree, _) = tracel();

        let taking: Vec<String> = tree
            .declarations()
            .filter(|declaration| declaration.arguments.iter().any(|a| a.name == "section"))
            .map(|declaration| declaration.path)
            .collect();

        assert_eq!(taking, ["rehearse"]);
    }

    #[test]
    fn given_a_scope_with_documented_flags_when_describing_its_command_then_the_help_is_its_own() {
        let (tree, _) = tracel();

        let rehearse = tree
            .declarations()
            .find(|declaration| declaration.path == "rehearse")
            .unwrap();

        assert_eq!(rehearse.summary, "Rehearse with a part of the choir");
    }

    #[rstest]
    #[case::named(&["tracel", "rehearse", "--section", "alto"], Some("alto"))]
    #[case::not_said(&["tracel", "rehearse"], None)]
    fn given_a_flag_of_a_scope_when_preparing_its_command_then_the_scope_holds_what_it_says(
        #[case] args: &[&str],
        #[case] section: Option<&str>,
    ) {
        let (tree, tracel) = tracel();
        let mut matches = tracel.get_matches_from(args);

        let command = tree
            .parse(&mut matches)
            .unwrap()
            .prepare(&ScopeFlags::default());

        assert_eq!(command.project(), section);
    }

    #[test]
    fn given_a_command_in_a_group_when_parsing_it_then_it_is_that_command() {
        let (tree, tracel) = tracel();
        let mut matches = tracel.get_matches_from(["tracel", "voice", "sing", "lullaby"]);

        let layout = tree.parse(&mut matches).unwrap().layout();

        assert!(matches!(layout, Layout::Flow(what) if what == "Sing lullaby"));
    }

    fn paths(declarations: impl Iterator<Item = Declaration>) -> Vec<String> {
        declarations.map(|declaration| declaration.path).collect()
    }

    #[test]
    fn given_a_command_that_hides_itself_when_listing_the_tree_then_it_is_left_out() {
        let tree = Tree::default()
            .command::<Greet>()
            .command::<Hum>()
            .group(Group::new("voice", "Use your voice").command::<Sing>());

        assert_eq!(paths(tree.listed()), ["greet", "voice sing"]);
    }

    #[test]
    fn given_a_command_that_hides_itself_when_declaring_the_tree_then_it_is_still_declared() {
        let tree = Tree::default().command::<Greet>().command::<Hum>();

        assert_eq!(paths(tree.declarations()), ["greet", "hum"]);
    }
}
