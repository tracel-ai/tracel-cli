use std::ffi::OsString;
use std::io::IsTerminal;

use clap::{CommandFactory, FromArgMatches, Parser};
use tracel_client::console::Env;

use crate::command::{Invocation, ScopeFlags};
use crate::commands;
use crate::console::Login;
use crate::context::{CliContext, PlaceFlags, Suggester};
use crate::environment;
use crate::error::{CliError, ErrorKind, ErrorReport, classify};
use crate::ui::{self, Declined, Format, FormatArg, Layout, Output, Place, StdoutClosed, Terminal};
use crate::workspace::{TracelProject, parse_project};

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
    pub command: Option<Invocation>,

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
    /// is kept by `run`, to be read once the job is described.
    pub fn try_parse_args<I, T>(args: I) -> Result<Self, clap::Error>
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString>,
    {
        let args: Vec<OsString> = args.into_iter().map(Into::into).collect();
        let mut matches = Self::command_for(&args).try_get_matches_from(&args)?;
        Self::from_arg_matches_mut(&mut matches).map_err(|error| error.format(&mut Self::command()))
    }

    /// The command line of `tracel`, with what the commands take beyond their definitions
    /// once they know the arguments `args` it is started with.
    pub fn command_for(args: &[OsString]) -> clap::Command {
        commands::extended(Self::command(), args)
    }

    /// The flags that say where the command works, as another that works there takes them.
    pub fn place_flags(&self) -> PlaceFlags {
        let mut flags = PlaceFlags::default();
        if let Some(directory) = &self.working_directory {
            let directory = directory.display().to_string();
            flags.directory.extend(["-C".to_string(), directory]);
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

/// Choose what `auto` means for a command with `layout`: human on a terminal and JSON
/// otherwise, except for a command that draws nothing, such as `auth token` and a `run`
/// that hands over to `cargo run`, whose stdout is plain text for another program.
fn auto_format(layout: &Layout, stdout_is_terminal: bool) -> Format {
    match layout {
        Layout::Bare => Format::Human,
        Layout::Read | Layout::Text | Layout::Flow(_) => Format::for_stdout(stdout_is_terminal),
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
        Some(command) => auto_format(&command.layout(), stdout_is_terminal),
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

    // A command that prints its own help, as `run --help` does with its job's flags, prints
    // clap's text whatever the format or TRACEL_ENV say, so it comes before the
    // environment is resolved.
    let suggester = commands::suggester(args.place_flags());
    if let Some(command) = &args.command
        && print_own_help(command, args.no_input, &suggester)
    {
        return;
    }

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
    let update = suggester.remedies().update.clone();
    let layout = command.layout();
    let command = command.prepare(&ScopeFlags {
        project: args.project.as_ref(),
        link: &suggester.remedies().link,
    });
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
        suggester,
        login,
    );
    if let Err(error) = command
        .run(context)
        .and_then(|outcome| outcome.finish(&output, &terminal))
    {
        fail(&with_update_hint(error, &update), &output, &terminal);
    }
}

/// Say to run `update`, the command that updates tracel, when `error` is the Tracel Console
/// refusing this version of it and names nothing else to do.
fn with_update_hint(error: anyhow::Error, update: &str) -> anyhow::Error {
    let unhinted =
        classify(&error) == ErrorKind::UpdateRequired && ErrorReport::new(&error).hint.is_none();
    match unhinted {
        true => CliError::new(ErrorKind::UpdateRequired, format!("{error:#}"))
            .with_hint(format!("Run `{update}`."))
            .into(),
        false => error,
    }
}

/// Print the help that `command` makes itself, when it was asked for it. Whether it did.
fn print_own_help(command: &Invocation, no_input: bool, suggester: &Suggester) -> bool {
    let (output, terminal) = ui::channels(Format::Human, no_input, Layout::Bare, Place::default());
    let Some(help) = command.help(&CliArgs::command(), &terminal, suggester) else {
        return false;
    };
    match help {
        // A reader that closes early (`tracel run --help | head`) is not an error.
        Ok(mut help) => {
            let _ = help.print_long_help();
        }
        Err(error) => fail(&error, &output, &terminal),
    }
    true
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

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::ApiErrorCode;

    use super::*;
    use crate::test_support::{api_error, invocation, parse};
    use crate::ui::{Declined, StdoutClosed};

    fn arguments(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn given_the_command_definitions_when_clap_checks_them_then_they_are_valid() {
        CliArgs::command().debug_assert();
    }

    #[rstest]
    #[case::nothing(&["projects", "list"], &[], &[], &[])]
    #[case::directory(&["-C", "training", "projects", "list"], &["-C", "training"], &[], &[])]
    #[case::project(&["projects", "list", "--project", "alice/demo"], &[], &["--project", "alice/demo"], &[])]
    #[case::project_and_staging(
        &["--staging", "2", "projects", "list", "--project=alice/demo"],
        &[],
        &["--project", "alice/demo"],
        &["--staging", "2"]
    )]
    #[case::development(&["--dev", "projects", "list"], &[], &[], &["--dev"])]
    fn given_flags_that_say_where_to_work_when_repeating_them_then_only_they_are(
        #[case] args: &[&str],
        #[case] directory: &[&str],
        #[case] project: &[&str],
        #[case] environment: &[&str],
    ) {
        let flags = parse(args).unwrap().place_flags();

        assert_eq!(flags.directory, directory);
        assert_eq!(flags.project, project);
        assert_eq!(flags.environment, environment);
    }

    #[rstest]
    #[case::auth_token(&["auth", "token"])]
    #[case::program(&["run", "--", "--epochs", "1"])]
    fn given_a_command_whose_stdout_is_its_own_when_piped_then_its_output_stays_text(
        #[case] args: &[&str],
    ) {
        let format = auto_format(&invocation(args).layout(), false);

        assert_eq!(format, Format::Human);
    }

    #[rstest]
    #[case::auth_status(&["auth", "status"])]
    #[case::named_job(&["run", "train"])]
    #[case::job_list(&["run", "--list"])]
    #[case::remote_run(&["run", "--remote", "gpu"])]
    #[case::datasets_list(&["datasets", "list"])]
    fn given_another_command_when_stdout_is_piped_then_its_output_is_json(#[case] args: &[&str]) {
        let format = auto_format(&invocation(args).layout(), false);

        assert_eq!(format, Format::Json);
    }

    #[test]
    fn given_another_command_when_stdout_is_a_terminal_then_its_output_is_text() {
        let format = auto_format(&invocation(&["auth", "status"]).layout(), true);

        assert_eq!(format, Format::Human);
    }

    #[rstest]
    #[case::run(&["run", "train"])]
    #[case::package(&["package"])]
    #[case::of_a_group(&["datasets", "list"])]
    #[case::of_a_group_of_projects(&["projects", "get"])]
    fn given_a_project_flag_when_preparing_a_command_on_a_project_then_its_header_names_it(
        #[case] args: &[&str],
    ) {
        let flag = parse_project("alice/demo").unwrap();

        let command = invocation(args).prepare(&ScopeFlags {
            project: Some(&flag),
            ..ScopeFlags::default()
        });

        assert_eq!(command.project(), Some("alice/demo"));
    }

    #[rstest]
    #[case::of_the_account(&["auth", "status"])]
    #[case::of_this_machine(&["unlink"])]
    #[case::of_a_group_of_the_account(&["projects", "list"])]
    fn given_a_project_flag_when_preparing_a_command_not_on_a_project_then_its_header_names_none(
        #[case] args: &[&str],
    ) {
        let flag = parse_project("alice/demo").unwrap();

        let command = invocation(args).prepare(&ScopeFlags {
            project: Some(&flag),
            ..ScopeFlags::default()
        });

        assert_eq!(command.project(), None);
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

    fn refused_version() -> anyhow::Error {
        api_error(412, ApiErrorCode::UnsupportedSdkVersion).into()
    }

    #[rstest]
    #[case::refused_version(refused_version(), Some("Run `tracel update --dev`."))]
    #[case::already_told_what_to_do(
        CliError::new(ErrorKind::UpdateRequired, "Too old.").with_hint("Reinstall.").into(),
        Some("Reinstall.")
    )]
    #[case::another_error(anyhow::anyhow!("Broken."), None)]
    fn given_an_error_when_saying_how_to_update_then_only_a_refused_version_is_told_to(
        #[case] error: anyhow::Error,
        #[case] hint: Option<&str>,
    ) {
        let error = with_update_hint(error, "tracel update --dev");

        assert_eq!(ErrorReport::new(&error).hint, hint);
    }
}
