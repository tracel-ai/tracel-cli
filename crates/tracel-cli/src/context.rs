use tracel_client::console::Env;
use url::Url;

use crate::console::Login;
use crate::environment;
use crate::tools::shell;
use crate::tools::tracel_config::TracelProject;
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

/// What a command runs with: stdout and stderr, the environment and project it targets,
/// and the user's login.
pub struct CliContext {
    terminal: Terminal,
    output: Output,
    environment: Env,
    project: Option<TracelProject>,
    place_flags: PlaceFlags,
    login: Login,
}

impl CliContext {
    pub fn new(
        terminal: Terminal,
        output: Output,
        environment: Env,
        project: Option<TracelProject>,
        place_flags: PlaceFlags,
        login: Login,
    ) -> Self {
        Self {
            terminal,
            output,
            environment,
            project,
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

    /// Return the project `--project` names, if any.
    pub fn project(&self) -> Option<&TracelProject> {
        self.project.as_ref()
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
    shell::command(
        ["tracel"]
            .into_iter()
            .chain(arguments.iter().copied())
            .chain(flags),
    )
}

#[cfg(test)]
mod tests {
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
}
