use std::borrow::Cow;
use std::path::{Path, PathBuf};

use tracel_client::console::Env;
use url::Url;

use crate::command::{Command, Paths, Suggestion};
#[cfg(test)]
use crate::command::{Greet, Group, Sing, Tree};
use crate::console::Login;
use crate::environment;
use crate::ui::{Output, Terminal};

/// The flags that said where a command works, so suggested commands can repeat them.
#[derive(Debug, Default)]
pub struct PlaceFlags {
    /// The one that chose the folder: `-C`.
    pub directory: Vec<String>,
    /// The one that chose the project: `--project`.
    pub project: Vec<String>,
    /// The one that chose the Tracel Console: `--dev` or `--staging`.
    pub environment: Vec<String>,
}

/// Commands that `console`, `command::scope` and `cli` put in their errors, written for where
/// the command works. They can't name the commands' types, so these are written before the
/// command runs.
#[derive(Debug, Default)]
pub struct Remedies {
    /// Logs in to the Tracel Console.
    pub log_in: String,
    /// Links the folder to a project.
    pub link: String,
    /// Links the folder to another project than the one it is linked to.
    pub relink: String,
    /// Lists the projects `--project` can name.
    pub list_projects: String,
    /// Updates tracel.
    pub update: String,
}

/// Writes the `tracel` commands that hints and next steps suggest: each by the words that
/// run it in the tree, with the flags that said where this command works.
pub struct Suggester {
    place_flags: PlaceFlags,
    paths: Paths,
    remedies: Remedies,
}

impl Suggester {
    /// Write commands by `paths`, with `place_flags`. `remedies` writes the commands that
    /// code under the commands suggests.
    pub fn new(
        place_flags: PlaceFlags,
        paths: Paths,
        remedies: impl FnOnce(&Self) -> Remedies,
    ) -> Self {
        let mut suggester = Self {
            place_flags,
            paths,
            remedies: Remedies::default(),
        };
        suggester.remedies = remedies(&suggester);
        suggester
    }

    /// Write `C`, with `arguments`, where this command works.
    pub fn command<C: Command>(&self, arguments: &[&str]) -> String {
        self.suggestion(&Suggestion::of::<C>(arguments))
    }

    /// Write `suggestion` where this command works.
    pub fn suggestion(&self, suggestion: &Suggestion) -> String {
        let PlaceFlags {
            directory,
            project,
            environment,
        } = &self.place_flags;
        self.write(
            suggestion,
            directory.iter().chain(project).chain(environment),
        )
    }

    /// Write `C`, with `arguments`, in the same folder and on the same Tracel Console, for a
    /// command that works on the project the folder is linked to, not on the one `--project`
    /// names.
    pub fn workspace_command<C: Command>(&self, arguments: &[&str]) -> String {
        let PlaceFlags {
            directory,
            environment,
            ..
        } = &self.place_flags;
        self.write(
            &Suggestion::of::<C>(arguments),
            directory.iter().chain(environment),
        )
    }

    /// Also write the commands `greet` and `voice sing`, which tests suggest.
    #[cfg(test)]
    pub fn with_samples(mut self) -> Self {
        let samples = Tree::default()
            .command::<Greet>()
            .group(Group::new("voice", "Use your voice").command::<Sing>());
        self.paths.by_command.extend(samples.paths().by_command);
        self
    }

    /// Write `C`, with `arguments`, on the same Tracel Console, for a command that doesn't
    /// work on the project.
    pub fn console_command<C: Command>(&self, arguments: &[&str]) -> String {
        self.write(
            &Suggestion::of::<C>(arguments),
            &self.place_flags.environment,
        )
    }

    pub fn remedies(&self) -> &Remedies {
        &self.remedies
    }

    fn write<'a>(
        &'a self,
        suggestion: &'a Suggestion,
        flags: impl IntoIterator<Item = &'a String>,
    ) -> String {
        tracel_command(&self.paths.words(suggestion), flags)
    }
}

/// What a command runs with: stdout and stderr, the environment it targets, and the user's
/// login.
pub struct CliContext {
    terminal: Terminal,
    output: Output,
    environment: Env,
    suggester: Suggester,
    login: Login,
}

impl CliContext {
    pub fn new(
        terminal: Terminal,
        output: Output,
        environment: Env,
        suggester: Suggester,
        login: Login,
    ) -> Self {
        Self {
            terminal,
            output,
            environment,
            suggester,
            login,
        }
    }

    pub fn login(&self) -> &Login {
        &self.login
    }

    pub fn web_console(&self) -> Url {
        environment::web_console(&self.environment)
    }

    pub fn terminal(&self) -> &Terminal {
        &self.terminal
    }

    /// Return stdout, for commands that write to it while they run: streams, or a
    /// program they run.
    pub fn output(&self) -> &Output {
        &self.output
    }

    pub fn environment(&self) -> Env {
        self.environment.clone()
    }

    pub fn environment_name(&self) -> String {
        environment::name(&self.environment)
    }

    pub fn api_url(&self) -> Url {
        self.environment.get_url()
    }

    /// Write the `tracel` command that runs `C` with `arguments` where this one works.
    pub fn command<C: Command>(&self, arguments: &[&str]) -> String {
        self.suggester.command::<C>(arguments)
    }

    /// Write `suggestion` where this command works.
    pub fn suggestion(&self, suggestion: &Suggestion) -> String {
        self.suggester.suggestion(suggestion)
    }

    /// Write the `tracel` command that runs `C` with `arguments` in the same folder and on
    /// the same Tracel Console, for one that works on the project the folder is linked to,
    /// not on the one `--project` names.
    pub fn workspace_command<C: Command>(&self, arguments: &[&str]) -> String {
        self.suggester.workspace_command::<C>(arguments)
    }

    /// Write the `tracel` command that runs `C` with `arguments` on the same Tracel Console,
    /// for one that doesn't work on the project.
    pub fn console_command<C: Command>(&self, arguments: &[&str]) -> String {
        self.suggester.console_command::<C>(arguments)
    }

    pub fn remedies(&self) -> &Remedies {
        self.suggester.remedies()
    }

    pub fn suggester(&self) -> &Suggester {
        &self.suggester
    }

    /// Where `path`, as the command was given it, is from the folder the command was typed
    /// in, which `-C` leaves it for.
    pub fn path_as_typed(&self, path: &Path) -> PathBuf {
        match self.suggester.place_flags.directory.last() {
            Some(directory) => Path::new(directory).join(path),
            None => path.to_path_buf(),
        }
    }
}

fn tracel_command<'a>(
    arguments: &[&'a str],
    flags: impl IntoIterator<Item = &'a String>,
) -> String {
    let flags = flags.into_iter().map(String::as_str);
    ["tracel"]
        .into_iter()
        .chain(arguments.iter().copied())
        .chain(flags)
        .map(quote)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Single-quote an argument unless every shell leaves it as it is.
pub fn quote(argument: &str) -> Cow<'_, str> {
    let plain = |c: char| c.is_alphanumeric() || "-_./:@%+,".contains(c);
    if !argument.is_empty() && argument.chars().all(plain) {
        return Cow::Borrowed(argument);
    }
    Cow::Owned(format!("'{}'", argument.replace('\'', r"'\''")))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::test_support::parse;

    /// Writes the commands of a tree that has `greet` and `voice sing`, where `flags` say
    /// the command works.
    fn suggester(flags: &[&str]) -> Suggester {
        let tree = Tree::default()
            .command::<Greet>()
            .group(Group::new("voice", "Use your voice").command::<Sing>());
        let place_flags = parse(flags).unwrap().place_flags();
        Suggester::new(place_flags, tree.paths(), |_| Remedies::default())
    }

    #[test]
    fn given_flags_that_say_where_to_work_when_suggesting_a_command_there_then_it_repeats_them() {
        let suggester = suggester(&["-C", "my training", "--project", "alice/demo", "--dev"]);

        let command = suggester.command::<Sing>(&["aria"]);

        assert_eq!(
            command,
            "tracel voice sing aria -C 'my training' --project alice/demo --dev"
        );
    }

    #[test]
    fn given_flags_that_say_where_to_work_when_suggesting_a_command_in_the_workspace_then_it_repeats_all_but_the_project()
     {
        let suggester = suggester(&["-C", "training", "--project", "alice/demo", "--dev"]);

        let command = suggester.workspace_command::<Greet>(&["--loud"]);

        assert_eq!(command, "tracel greet --loud -C training --dev");
    }

    #[test]
    fn given_flags_that_say_where_to_work_when_suggesting_a_command_on_the_console_then_it_repeats_the_environment()
     {
        let suggester = suggester(&["-C", "training", "--project", "alice/demo", "--dev"]);

        let command = suggester.console_command::<Greet>(&[]);

        assert_eq!(command, "tracel greet --dev");
    }

    #[rstest]
    #[case::option("--project")]
    #[case::path("../out/weights-v1.2")]
    #[case::project("alice/demo")]
    #[case::accents("modèle")]
    fn given_an_argument_no_shell_changes_when_suggesting_a_command_then_it_is_as_it_is(
        #[case] argument: &str,
    ) {
        let command = tracel_command(&[argument], []);

        assert_eq!(command, format!("tracel {argument}"));
    }

    #[rstest]
    #[case::empty("", "''")]
    #[case::space("my weights", "'my weights'")]
    #[case::variable("$HOME/weights", "'$HOME/weights'")]
    #[case::home("~/weights", "'~/weights'")]
    #[case::pattern("weights*", "'weights*'")]
    #[case::quote("jo's", r"'jo'\''s'")]
    fn given_an_argument_a_shell_changes_when_suggesting_a_command_then_it_is_quoted(
        #[case] argument: &str,
        #[case] quoted: &str,
    ) {
        let command = tracel_command(&[argument], []);

        assert_eq!(command, format!("tracel {quoted}"));
    }
}
