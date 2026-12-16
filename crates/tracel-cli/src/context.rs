use std::borrow::Cow;
use std::path::{Path, PathBuf};

use tracel_client::console::Env;
use url::Url;

use crate::console::Login;
use crate::environment;
use crate::ui::{Output, Terminal};

/// The flags that said where a command works, for the commands it suggests to repeat.
#[derive(Debug, Default)]
pub struct PlaceFlags {
    /// The one that chose the folder: `-C`.
    pub directory: Vec<String>,
    /// The one that chose the project: `--project`.
    pub project: Vec<String>,
    /// The one that chose the Tracel Console: `--dev` or `--staging`.
    pub environment: Vec<String>,
}

/// What a command runs with: stdout and stderr, the environment it targets, and the user's
/// login.
pub struct CliContext {
    terminal: Terminal,
    output: Output,
    environment: Env,
    place_flags: PlaceFlags,
    login: Login,
}

impl CliContext {
    pub fn new(
        terminal: Terminal,
        output: Output,
        environment: Env,
        place_flags: PlaceFlags,
        login: Login,
    ) -> Self {
        Self {
            terminal,
            output,
            environment,
            place_flags,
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

    /// Write the `tracel` command that runs `arguments` where this one works.
    pub fn command(&self, arguments: &[&str]) -> String {
        let PlaceFlags {
            directory,
            project,
            environment,
        } = &self.place_flags;
        tracel_command(
            arguments,
            directory.iter().chain(project).chain(environment),
        )
    }

    /// Write the `tracel` command that runs `arguments` in the same folder and on the same
    /// Tracel Console, for one that works on the project the folder is linked to, not on
    /// the one `--project` names.
    pub fn workspace_command(&self, arguments: &[&str]) -> String {
        let PlaceFlags {
            directory,
            environment,
            ..
        } = &self.place_flags;
        tracel_command(arguments, directory.iter().chain(environment))
    }

    /// Where `path`, as the command was given it, is from the folder the command was typed
    /// in, which `-C` leaves it for.
    pub fn path_as_typed(&self, path: &Path) -> PathBuf {
        match self.place_flags.directory.last() {
            Some(directory) => Path::new(directory).join(path),
            None => path.to_path_buf(),
        }
    }

    /// Write the `tracel` command that runs `arguments` on the same Tracel Console, for
    /// one that doesn't work on the project.
    pub fn console_command(&self, arguments: &[&str]) -> String {
        tracel_command(arguments, &self.place_flags.environment)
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
    use crate::test_support::context;

    #[test]
    fn given_flags_that_say_where_to_work_when_suggesting_a_command_there_then_it_repeats_them() {
        let context = context(&["-C", "my training", "--project", "alice/demo", "--dev"]);

        let command = context.command(&["datasets", "list"]);

        assert_eq!(
            command,
            "tracel datasets list -C 'my training' --project alice/demo --dev"
        );
    }

    #[test]
    fn given_flags_that_say_where_to_work_when_suggesting_a_command_in_the_workspace_then_it_repeats_all_but_the_project()
     {
        let context = context(&["-C", "training", "--project", "alice/demo", "--dev"]);

        let command = context.workspace_command(&["run", "--list"]);

        assert_eq!(command, "tracel run --list -C training --dev");
    }

    #[test]
    fn given_flags_that_say_where_to_work_when_suggesting_a_command_on_the_console_then_it_repeats_the_environment()
     {
        let context = context(&["-C", "training", "--project", "alice/demo", "--dev"]);

        let command = context.console_command(&["project", "list"]);

        assert_eq!(command, "tracel project list --dev");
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
