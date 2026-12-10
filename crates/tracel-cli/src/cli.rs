use std::ffi::OsString;
use std::io::IsTerminal;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use tracel_client::console::Env;

use crate::command::{Invocation, ReadyCommand};
use crate::commands;
use crate::console::Login;
use crate::context::{CliContext, PlaceFlags};
use crate::environment;
use crate::error::{CliError, ErrorKind, ErrorReport};
use crate::helpers::{parse_project, resolve_project};
use crate::tools::tracel_config::TracelProject;
use crate::ui::{
    self, Declined, Format, FormatArg, Layout, Outcome, Output, Place, StdoutClosed, Terminal,
};

#[derive(Parser, Debug)]
#[clap(
    name = "tracel",
    author,
    version,
    about = "Train, track and share Burn models with the Tracel Console",
    long_about = None
)]
pub struct CliArgs {
    #[command(subcommand)]
    pub command: Option<Chosen>,

    /// Choose the output format
    #[arg(short, long, global = true, value_enum, conflicts_with = "json")]
    pub output: Option<FormatArg>,

    /// Print machine-readable JSON
    #[arg(long, global = true, conflicts_with = "output")]
    pub json: bool,

    /// Fail instead of asking for input
    #[arg(long, global = true)]
    pub no_input: bool,

    /// Use this Tracel Console project
    #[arg(long, global = true, value_name = "NAMESPACE/NAME", value_parser = parse_project)]
    pub project: Option<TracelProject>,

    /// Run as if started in this directory
    #[arg(short = 'C', global = true, value_name = "DIR")]
    pub working_directory: Option<std::path::PathBuf>,

    /// Use the development environment
    #[arg(long, global = true, action = clap::ArgAction::SetTrue, hide = true, conflicts_with = "staging")]
    pub dev: bool,

    /// Use this staging environment
    #[arg(
        long,
        global = true,
        value_name = "VERSION",
        hide = true,
        conflicts_with = "dev"
    )]
    pub staging: Option<u8>,
}

impl CliArgs {
    /// Parse the arguments `tracel` was started with.
    ///
    /// `tracel run <job>` also takes the job's own flags: each long flag `run` doesn't take
    /// is kept in `RunArgs::job_flags`, to be read once the job is described.
    pub fn try_parse_args<I, T>(args: I) -> Result<Self, clap::Error>
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString>,
    {
        let args: Vec<OsString> = args.into_iter().map(Into::into).collect();
        let mut matches =
            commands::run::with_job_flags(Self::command(), &args).try_get_matches_from(&args)?;
        let job_flags = matches
            .subcommand_matches("run")
            .map(commands::run::job_flags)
            .unwrap_or_default();
        let mut args = Self::from_arg_matches_mut(&mut matches)
            .map_err(|error| error.format(&mut Self::command()))?;
        if let Some(Chosen::Enum(Commands::Run(run))) = &mut args.command {
            run.job_flags = job_flags;
        }
        Ok(args)
    }

    /// The flags that say where the command works, as another that works there takes them.
    pub fn place_flags(&self) -> PlaceFlags {
        let mut flags = PlaceFlags::default();
        if let Some(directory) = &self.working_directory {
            let directory = directory.display().to_string();
            flags.project.extend(["-C".to_string(), directory]);
        }
        if let Some(project) = &self.project {
            let project = project.to_string();
            flags.project.extend(["--project".to_string(), project]);
        }
        if self.dev {
            flags.environment.push("--dev".to_string());
        }
        if let Some(version) = self.staging {
            let version = version.to_string();
            flags.environment.extend(["--staging".to_string(), version]);
        }
        flags
    }
}

/// The command `tracel` was asked for.
#[derive(Subcommand, Debug)]
pub enum Chosen {
    #[command(flatten)]
    Enum(Commands),
    #[command(flatten)]
    Tree(Invocation),
}

impl Chosen {
    /// How it shows on a terminal.
    fn layout(&self) -> Layout {
        match self {
            Self::Enum(command) => command.layout(),
            Self::Tree(command) => command.layout(),
        }
    }

    /// Choose what `auto` means: human on a terminal and JSON otherwise, except for a
    /// command that draws nothing, such as `auth token` and a `run` that hands over to
    /// `cargo run`, whose stdout is plain text for another program.
    fn auto_format(&self, stdout_is_terminal: bool) -> Format {
        match self.layout() {
            Layout::Bare => Format::Human,
            Layout::Read | Layout::Text | Layout::Flow(_) => Format::for_stdout(stdout_is_terminal),
        }
    }

    /// Find where it works, given the project `--project` names.
    pub fn prepare(self, flag: Option<&TracelProject>) -> ReadyCommand {
        match self {
            Self::Enum(command) => command.prepare(flag),
            Self::Tree(command) => command.prepare(flag),
        }
    }
}

/// The commands that are not in the tree yet.
#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Run a job locally or on a compute provider
    Run(commands::run::RunArgs),
    /// Upload a code version of the workspace
    Package(commands::package::PackageArgs),
    /// Log in to the Tracel Console
    Login(commands::login::LoginArgs),
    /// Log out of the Tracel Console
    Logout,
    /// Show your login, or print an access token
    Auth(commands::auth::AuthArgs),
    /// Browse and compare experiments, their metrics and logs
    #[command(visible_alias = "exp")]
    Experiments(commands::experiments::ExperimentsArgs),
    /// Browse, follow and cancel jobs
    Jobs(commands::jobs::JobsArgs),
    /// Link the workspace to a Tracel Console project
    Init(commands::init::InitArgs),
    /// Unlink the workspace from its project
    Unlink(commands::unlink::UnlinkArgs),
    /// Show who you are logged in as
    Me,
    /// Show the current project, or list projects
    Project(commands::project::ProjectArgs),
    /// Browse and manage models
    Models(commands::models::ModelsArgs),
    /// Browse and download experiment artifacts
    Artifacts(commands::artifacts::ArtifactsArgs),
}

impl Commands {
    /// How the command draws on a terminal.
    fn layout(&self) -> Layout {
        match self {
            Self::Run(args) => args.layout(),
            Self::Auth(args) => args.layout(),
            Self::Package(_) => Layout::flow("Package a code version"),
            Self::Login(args) => args.layout(),
            Self::Logout => Layout::flow("Log out of the Tracel Console"),
            Self::Experiments(args) => args.layout(),
            Self::Jobs(args) => args.layout(),
            Self::Init(_) => Layout::flow("Link this workspace to a Tracel Console project"),
            Self::Unlink(_) => Layout::flow("Unlink this workspace from its project"),
            Self::Me | Self::Project(_) => Layout::Read,
            Self::Models(args) => args.layout(),
            Self::Artifacts(args) => args.layout(),
        }
    }

    /// Whether the command works in a project, which its header then names.
    fn in_project(&self) -> bool {
        matches!(
            self,
            Self::Package(_)
                | Self::Experiments(_)
                | Self::Jobs(_)
                | Self::Run(_)
                | Self::Models(_)
                | Self::Artifacts(_)
        )
    }

    /// Find the project its header names, given the one `--project` names.
    fn prepare(self, flag: Option<&TracelProject>) -> ReadyCommand {
        let project = self
            .in_project()
            .then(|| resolve_project(flag).ok())
            .flatten()
            .map(|resolved| resolved.project.to_string());
        ReadyCommand::new(project, move |context| handle_command(self, context))
    }
}

pub fn cli_main() {
    let args = match CliArgs::try_parse_args(std::env::args_os()) {
        Ok(args) => args,
        Err(error) if !error.use_stderr() => error.exit(),
        Err(error) => {
            let format = usage_format(
                std::env::args_os().skip(1),
                std::env::var("TRACEL_OUTPUT").ok().as_deref(),
                std::io::stdout().is_terminal(),
            );
            if format == Format::Human {
                error.exit();
            }
            fail_early(&usage_error(&error).into(), format);
        }
    };

    let stdout_is_terminal = std::io::stdout().is_terminal();
    let auto = match &args.command {
        Some(command) => command.auto_format(stdout_is_terminal),
        None => Format::for_stdout(stdout_is_terminal),
    };
    let format = Format::resolve(
        args.output,
        args.json,
        std::env::var("TRACEL_OUTPUT").ok().as_deref(),
        auto,
    );

    if let Some(directory) = &args.working_directory
        && let Err(error) = std::env::set_current_dir(directory)
    {
        let error = CliError::new(
            ErrorKind::Usage,
            format!(
                "Can't change to directory '{}': {error}",
                directory.display()
            ),
        );
        fail_early(&error.into(), format.unwrap_or(auto));
    }

    // `run --help` is clap's text whatever the format or TRACEL_ENV say, so it comes
    // before the environment is resolved.
    if let Some(Chosen::Enum(Commands::Run(run))) = &args.command
        && run.help
    {
        let (output, terminal) =
            ui::channels(Format::Human, args.no_input, Layout::Bare, Place::default());
        match commands::run::help(run, CliArgs::command(), &terminal) {
            // A reader that closes early (`tracel run --help | head`) is not an error.
            Ok(mut help) => {
                let _ = help.print_long_help();
            }
            Err(error) => fail(&error, &output, &terminal),
        }
        return;
    }

    let place_flags = args.place_flags();
    let Some(command) = args.command else {
        // A reader that closes early (`tracel | head`) is not an error.
        let _ = CliArgs::command().print_help();
        return;
    };

    let format = format.unwrap_or_else(|error| fail_early(&error.into(), auto));
    let environment_value =
        std::env::var_os("TRACEL_ENV").map(|value| value.to_string_lossy().into_owned());
    let environment = environment::resolve(args.dev, args.staging, environment_value.as_deref())
        .unwrap_or_else(|error| fail_early(&error.into(), format));
    let layout = command.layout();
    let command = command.prepare(args.project.as_ref());
    let place = Place {
        project: command.project().map(str::to_string),
        environment: match environment {
            Env::Production => None,
            _ => Some(environment::name(&environment)),
        },
    };
    let (output, terminal) = ui::channels(format, args.no_input, layout, place);

    let login = Login::of_user(environment.clone());
    let context = CliContext::new(
        terminal.clone(),
        output.clone(),
        environment,
        args.project,
        place_flags,
        login,
    );
    if let Err(error) = command
        .run(context)
        .and_then(|outcome| output.finish(outcome))
    {
        fail(&error, &output, &terminal);
    }
}

/// How a command that stopped on an error ends.
enum Stop<'a> {
    /// Its reader closed stdout, having got all it wanted.
    Closed,
    /// The user answered a prompt no, and the command ends on what it didn't do.
    Declined(&'a str),
    Failed(ErrorReport<'a>),
}

impl<'a> Stop<'a> {
    fn of(error: &'a anyhow::Error) -> Self {
        if error.chain().any(|cause| cause.is::<StdoutClosed>()) {
            return Self::Closed;
        }
        match error
            .chain()
            .find_map(|cause| cause.downcast_ref::<Declined>())
        {
            Some(declined) => Self::Declined(declined.outcome()),
            None => Self::Failed(ErrorReport::new(error)),
        }
    }

    fn exit_code(&self) -> i32 {
        match self {
            Self::Closed | Self::Declined(_) => 0,
            Self::Failed(report) => report.exit_code,
        }
    }
}

/// End a command that stopped on `error`: report a failure on both channels, and exit
/// with its code.
fn fail(error: &anyhow::Error, output: &Output, terminal: &Terminal) -> ! {
    let stop = Stop::of(error);
    match &stop {
        Stop::Closed => {}
        Stop::Declined(outcome) => terminal.outro(outcome),
        Stop::Failed(report) => {
            output.error(report);
            terminal.error(report);
        }
    }
    std::process::exit(stop.exit_code())
}

/// Fail before the command's channels exist.
fn fail_early(error: &anyhow::Error, format: Format) -> ! {
    let (output, terminal) = ui::channels(format, true, Layout::Bare, Place::default());
    fail(error, &output, &terminal)
}

/// Turn arguments that did not parse into a usage error, without clap's "error: "
/// prefix.
fn usage_error(error: &clap::Error) -> CliError {
    let message = error.to_string();
    let message = message.trim();
    CliError::new(
        ErrorKind::Usage,
        message.strip_prefix("error: ").unwrap_or(message),
    )
}

/// Choose the format for an error in arguments that did not parse, from the output
/// flags among them and `environment`, the value of TRACEL_OUTPUT.
fn usage_format(
    arguments: impl IntoIterator<Item = OsString>,
    environment: Option<&str>,
    stdout_is_terminal: bool,
) -> Format {
    let mut arguments = arguments.into_iter();
    let mut flag = None;
    let mut json = false;
    while let Some(argument) = arguments.next() {
        let argument = argument.to_string_lossy();
        if argument == "--" {
            break;
        }
        if argument == "--json" {
            json = true;
        } else {
            let value = if argument == "--output" || argument == "-o" {
                arguments
                    .next()
                    .map(|value| value.to_string_lossy().into_owned())
            } else {
                argument
                    .strip_prefix("--output=")
                    .or_else(|| argument.strip_prefix("-o"))
                    .map(str::to_owned)
            };
            if let Some(value) = value {
                flag = Some(match value.as_str() {
                    "human" => FormatArg::Human,
                    "json" => FormatArg::Json,
                    _ => FormatArg::Auto,
                });
            }
        }
    }
    let auto = Format::for_stdout(stdout_is_terminal);
    Format::resolve(flag, json, environment, auto).unwrap_or(auto)
}

fn handle_command(command: Commands, context: CliContext) -> anyhow::Result<Outcome> {
    match command {
        Commands::Run(run_args) => commands::run::handle_command(run_args, context),
        Commands::Package(package_args) => commands::package::handle_command(package_args, context),
        Commands::Login(login_args) => commands::login::handle_command(login_args, context),
        Commands::Logout => commands::logout::handle_command(context),
        Commands::Auth(auth_args) => commands::auth::handle_command(auth_args, context),
        Commands::Experiments(experiments_args) => {
            commands::experiments::handle_command(experiments_args, context)
        }
        Commands::Jobs(jobs_args) => commands::jobs::handle_command(jobs_args, context),
        Commands::Init(init_args) => commands::init::handle_command(init_args, context),
        Commands::Unlink(unlink_args) => commands::unlink::handle_command(unlink_args, context),
        Commands::Me => commands::me::handle_command(context),
        Commands::Project(args) => commands::project::handle_command(args, context),
        Commands::Models(args) => commands::models::handle_command(args, context),
        Commands::Artifacts(args) => commands::artifacts::handle_command(args, context),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::classify;
    use crate::test_support::{chosen, parse};
    use crate::ui::{Declined, StdoutClosed};

    fn arguments(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn given_the_command_definitions_when_clap_checks_them_then_they_are_valid() {
        CliArgs::command().debug_assert();
    }

    #[rstest]
    #[case::nothing(&["me"], &[], &[])]
    #[case::directory(&["-C", "training", "me"], &["-C", "training"], &[])]
    #[case::project(&["me", "--project", "alice/demo"], &["--project", "alice/demo"], &[])]
    #[case::project_and_staging(
        &["--staging", "2", "me", "--project=alice/demo"],
        &["--project", "alice/demo"],
        &["--staging", "2"]
    )]
    #[case::development(&["--dev", "me"], &[], &["--dev"])]
    fn given_flags_that_say_where_to_work_when_repeating_them_then_only_they_are(
        #[case] args: &[&str],
        #[case] project: &[&str],
        #[case] environment: &[&str],
    ) {
        let flags = parse(args).unwrap().place_flags();

        assert_eq!(flags.project, project);
        assert_eq!(flags.environment, environment);
    }

    #[rstest]
    #[case::auth_token(&["auth", "token"])]
    #[case::program(&["run", "--", "--epochs", "1"])]
    fn given_a_command_whose_stdout_is_its_own_when_piped_then_its_output_stays_text(
        #[case] args: &[&str],
    ) {
        let format = chosen(args).auto_format(false);

        assert_eq!(format, Format::Human);
    }

    #[rstest]
    #[case::me(&["me"])]
    #[case::named_job(&["run", "train"])]
    #[case::job_list(&["run", "--list"])]
    #[case::remote_run(&["run", "--remote", "gpu"])]
    #[case::of_the_tree(&["datasets", "list"])]
    fn given_another_command_when_stdout_is_piped_then_its_output_is_json(#[case] args: &[&str]) {
        let format = chosen(args).auto_format(false);

        assert_eq!(format, Format::Json);
    }

    #[test]
    fn given_another_command_when_stdout_is_a_terminal_then_its_output_is_text() {
        let format = chosen(&["me"]).auto_format(true);

        assert_eq!(format, Format::Human);
    }

    #[rstest]
    #[case::of_the_enum(&["models", "list"])]
    #[case::of_the_tree(&["datasets", "list"])]
    fn given_a_project_flag_when_preparing_a_command_on_a_project_then_its_header_names_it(
        #[case] args: &[&str],
    ) {
        let flag = parse_project("alice/demo").unwrap();

        let command = chosen(args).prepare(Some(&flag));

        assert_eq!(command.project(), Some("alice/demo"));
    }

    #[rstest]
    #[case::json_flag(&["models", "get", "--json"])]
    #[case::output_flag(&["-o", "json", "models", "get"])]
    #[case::output_equals(&["--output=json", "models", "get"])]
    #[case::output_attached(&["-ojson", "models", "get"])]
    fn given_an_output_flag_among_arguments_that_do_not_parse_when_reporting_then_the_error_is_json(
        #[case] args: &[&str],
    ) {
        let format = usage_format(arguments(args), None, true);

        assert_eq!(format, Format::Json);
    }

    #[test]
    fn given_tracel_output_json_when_arguments_do_not_parse_then_the_error_is_json() {
        let format = usage_format(arguments(&["models", "get"]), Some("json"), true);

        assert_eq!(format, Format::Json);
    }

    #[test]
    fn given_an_output_flag_and_tracel_output_when_arguments_do_not_parse_then_the_flag_wins() {
        let format = usage_format(
            arguments(&["models", "get", "-o", "human"]),
            Some("json"),
            true,
        );

        assert_eq!(format, Format::Human);
    }

    #[test]
    fn given_json_after_a_double_dash_when_arguments_do_not_parse_then_it_is_not_an_output_flag() {
        let format = usage_format(arguments(&["run", "--", "--json"]), None, true);

        assert_eq!(format, Format::Human);
    }

    #[test]
    fn given_arguments_that_do_not_parse_when_reporting_them_then_it_is_a_usage_error_without_clap_prefix()
     {
        let parse_error = parse(&["models", "get", "--unknown"]).unwrap_err();

        let error = anyhow::Error::new(usage_error(&parse_error));

        assert_eq!(classify(&error), ErrorKind::Usage);
        assert!(!error.to_string().starts_with("error:"), "{error}");
    }

    #[test]
    fn given_a_reader_that_closed_stdout_when_the_command_stops_then_it_exits_with_0() {
        let error = anyhow::Error::new(StdoutClosed).context("Can't write the result");

        let stop = Stop::of(&error);

        assert!(matches!(stop, Stop::Closed));
        assert_eq!(stop.exit_code(), 0);
    }

    #[test]
    fn given_a_declined_prompt_when_the_command_stops_then_it_ends_on_its_outcome_with_0() {
        let error = anyhow::Error::new(Declined::new("Nothing was linked."))
            .context("Can't link the workspace");

        let stop = Stop::of(&error);

        assert!(matches!(stop, Stop::Declined("Nothing was linked.")));
        assert_eq!(stop.exit_code(), 0);
    }

    #[test]
    fn given_a_failure_when_the_command_stops_then_it_exits_with_the_failure_code() {
        let error = anyhow::Error::new(CliError::new(ErrorKind::NotFound, "No model 'w'."));

        let stop = Stop::of(&error);

        assert_eq!(stop.exit_code(), 5);
    }
}
