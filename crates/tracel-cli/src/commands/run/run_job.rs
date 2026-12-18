use std::io;
use std::path::PathBuf;

use anyhow::Context;
use clap::{ArgAction, ArgGroup, Args};
use serde::Serialize;
use serde_json::Value;
use tracel_client::console::Env;
use tracel_job::{DefinitionsFile, JobDefinition};

use crate::command::{Command, CommandLine, Confirmation, Effect, Project, ProjectSelection};
use crate::commands::experiments::{ExperimentSelector, parse_experiment};
use crate::commands::jobs::job_command;
use crate::commands::package::Packaging;
use crate::context::{CliContext, Suggester};
use crate::environment;
use crate::error::{CliError, ErrorKind};
use crate::ui::{FlowResult, Human, Layout, Outcome, Render, Table, Terminal, list_summary};
use crate::workspace::{cargo_command, require_cargo_workspace};

use super::describe::{Described, describe, find_job};
use super::input::{self, Assignment};
use super::job_flags::{self, JobFlags};
use super::launch::{Launch, Target, exit_error, launch, select_target};
use super::remote::{self, RemoteRun};

/// Run a job locally or on a compute provider
///
/// It needs the Cargo workspace. Jobs come from the binary of a workspace package that depends
/// on the `tracel` crate and runs them with `tracel::runtime::Jobs`. When several binaries do,
/// `--bin <name>` picks one, and without it the `default-run` of their package does when they
/// share one. Otherwise `run` fails with `USAGE`. The binary is built with
/// `cargo build --release --package <package> --bin <binary>`, which is the build that
/// `--remote --mode binary` uploads for this machine, and cargo's output shows only when the
/// build fails. To list its jobs, it runs with `TRACEL_DESCRIBE=<path>` and has 10 seconds to
/// write their definitions there, or `run` fails with `TIMEOUT`. They are cached in
/// `target/tracel/jobs.json` until the binary changes.
///
/// `run <job>` starts from the job's example input, or from the input of the experiment `--like`
/// names, which needs the project and fails with `NOT_FOUND` when that experiment recorded none.
/// Each `-c` file is merged onto it as a JSON merge patch (RFC 7386), then the job's flags set
/// their fields, then each `--set <path>=<value>` sets one value at a dotted path with array
/// indices, such as `layers[0].size`. A value that isn't JSON is a string. An input that doesn't
/// match the job's schema fails with `USAGE`, and a schema that can't be used only warns.
///
/// A job whose input has a JSON schema has flags, one per field, typed by the schema, and a job
/// without one fails with `USAGE` when given a flag. A nested field's flag joins the keys with
/// dots and writes `_` as `-`, as in `--optimizer.weight-decay`. A boolean flag without a value
/// is `true`, and an array, a map or an optional object takes JSON. A field whose flag has the
/// name of one of `run`'s own, such as `offline`, is set with `--set`.
///
/// The job runs as `<binary> <job> <input>`, with stdin closed, and with JSON output its stdout
/// goes to stderr. The run is recorded on the Tracel Console when a project is selected and a
/// credential is available, and on this machine otherwise or with `--offline`. The program gets
/// `TRACEL_TARGET` (`console` or `offline`), `TRACEL_ENV`, and `TRACEL_NAMESPACE` and
/// `TRACEL_PROJECT` when a project is selected. Its exit code says how the job ended: 0 is
/// completed, 2 is a job or input the program rejected, which fails with `USAGE`, and any other
/// code or a signal is a failure, which fails with `FAILED`. Ctrl-C, SIGTERM or SIGHUP kills the
/// job, and on Unix the processes it started, and fails with `FAILED`. Without a job,
/// `run -- <args>` is `cargo run --release -- <args>`.
///
/// `--remote <group>` packages the workspace as `package` does, then queues the code version as
/// a job on that compute provider group, with the resolved input; with a job, the binary that
/// defines it is the one packaged. Without a job, the job command is the arguments after `--`,
/// each in single quotes when it is empty, starts with `#`, or contains a space, tab, newline,
/// quote, double quote or backslash. It asks before uploading anything, naming the group and
/// the code version, and without a terminal it fails with `CONFIRMATION_REQUIRED` before it
/// packages anything unless `--yes` answers. In human output, it ends on the commands that
/// follow the job's logs and wait for it. `--dry-run` packages and shows the job without
/// logging in, uploading or queuing. `--follow` shows every line the job writes, then fails
/// with `FAILED` unless the job completed, as `jobs wait` does. A queued job that the Tracel
/// Console gave no number can't be followed: it fails with `INTERNAL` after queuing, and the job
/// stays queued.
#[derive(Args, Debug)]
#[command(group(
    ArgGroup::new("packaging")
        .args(["mode", "targets", "install_targets"])
        .multiple(true)
        .requires("remote")
))]
#[command(group(ArgGroup::new("selection").args(["job", "list", "remote"]).multiple(true)))]
#[command(mut_arg("bin", |arg| arg.requires("selection")))]
#[command(mut_arg("yes", |yes| yes.help("Queue without asking").requires("remote")))]
#[command(disable_help_flag = true)]
pub struct RunJob {
    /// Job to run, then its own flags
    #[arg(value_name = "JOB", conflicts_with = "forwarded")]
    pub job: Option<String>,
    #[command(flatten)]
    pub job_flags: JobFlags,
    /// List the jobs your program defines
    #[arg(long, conflicts_with_all = ["job", "remote", "forwarded"])]
    pub list: bool,
    /// Merge this JSON file onto the input; repeat for more
    #[arg(short = 'c', long = "config", value_name = "FILE", requires = "job")]
    pub configs: Vec<PathBuf>,
    /// Set an input value, such as optimizer.lr=0.01; repeat for more
    #[arg(
        long = "set",
        value_name = "PATH=VALUE",
        value_parser = input::parse_assignment,
        requires = "job"
    )]
    pub assignments: Vec<Assignment>,
    /// Start from the input this experiment recorded
    #[arg(long, value_name = "NUM|latest", value_parser = parse_experiment, requires = "job")]
    pub like: Option<ExperimentSelector>,
    /// Record the run on this machine
    #[arg(long, requires = "job", conflicts_with = "remote")]
    pub offline: bool,
    /// Queue the job on this compute provider group
    #[arg(long, value_name = "GROUP")]
    pub remote: Option<String>,
    #[command(flatten)]
    pub package: Packaging,
    #[command(flatten)]
    pub confirmation: Confirmation,
    /// Package it without uploading or queuing anything
    #[arg(long, requires = "remote", conflicts_with_all = ["follow", "yes"])]
    pub dry_run: bool,
    /// Follow its logs until it finishes
    #[arg(long, requires = "remote")]
    pub follow: bool,
    /// Arguments for the program, without a job
    #[arg(last = true, value_name = "ARGS")]
    pub forwarded: Vec<String>,
    /// Print help, with a job's own flags
    #[arg(short, long, action = ArgAction::SetTrue)]
    pub help: bool,
}

impl Command for RunJob {
    const NAME: &'static str = "run";
    const EFFECT: Effect = Effect::Spend;
    const RETURNS: &'static str = r#"With `--list`, the `protocol`, the `sdk_version` and the `jobs`, each with its `name`, `description`, `input_schema` and `input_example`; with a job, its `job`, `input`, `target` (`console` or `offline`) and `exit_code`; with `--remote`, the `job_num` (null when the Tracel Console does not return it), `job_id`, `group`, `digest`, `version_id`, `command` and whether it `uploaded`, or with `--dry-run` the `namespace`, `project`, `group`, `mode`, `digest` and `command`; with `--remote --follow`, the queued job with `"type":"queued"` added, then the job's log events; and with `-- <args>`, no JSON but what the program writes."#;
    type Scope = ProjectSelection;
    type Output = Outcome;

    /// A run of the workspace without a job draws nothing: its output is the program's.
    fn layout(&self) -> Layout {
        match (&self.job, &self.remote) {
            _ if self.list => Layout::Read,
            (Some(job), Some(group)) => Layout::flow(format!("Run job '{job}' on {group}")),
            (Some(job), None) => Layout::flow(format!("Run job '{job}'")),
            (None, Some(group)) => Layout::flow(format!("Run the workspace on {group}")),
            (None, None) => Layout::Bare,
        }
    }

    fn extend(command: clap::Command, line: &CommandLine<'_>) -> clap::Command {
        job_flags::with_job_flags(command, line)
    }

    fn help(
        &self,
        tracel: &clap::Command,
        terminal: &Terminal,
        suggester: &Suggester,
    ) -> Option<anyhow::Result<clap::Command>> {
        self.help.then(|| {
            let run_program = Self::program_run(suggester);
            self.help_with_job_flags(tracel.clone(), terminal, &run_program)
        })
    }

    fn run(self, selection: ProjectSelection, context: &CliContext) -> anyhow::Result<Outcome> {
        if let Some(group) = &self.remote {
            let (packaging, confirmation) = (&self.package, &self.confirmation);
            remote::check(
                group,
                packaging,
                confirmation,
                self.dry_run,
                context.terminal(),
            )?;
        }
        if self.list {
            return self.list_jobs(context);
        }
        match (&self.job, &self.remote) {
            (Some(job), _) => self.run_job(job, &selection, context),
            (None, Some(group)) => self.queue_workspace(group, &selection, context),
            (None, None) => run_program(&self.forwarded, &selection, context),
        }
    }
}

impl RunJob {
    /// After a job, the help has the job's own flags.
    fn help_with_job_flags(
        &self,
        tracel: clap::Command,
        terminal: &Terminal,
        run_program: &str,
    ) -> anyhow::Result<clap::Command> {
        let tracel = match &self.job {
            Some(job) => {
                let workspace = require_cargo_workspace()?;
                let bin = self.package.bin.as_deref();
                let described = describe(terminal, &workspace, bin, run_program)?;
                job_flags::job_help(tracel, find_job(&described.definitions, job)?)
            }
            None => tracel,
        };
        Ok(job_flags::run_command(&tracel))
    }

    /// Make the run on `group` of a job, or of the workspace, whose program runs with
    /// `command`. A `bin` found for the job is the one packaged.
    fn remote_run<'a>(
        &self,
        group: &'a str,
        command: String,
        bin: Option<String>,
    ) -> RemoteRun<'a> {
        RemoteRun {
            group,
            command,
            packaging: Packaging {
                bin: bin.or_else(|| self.package.bin.clone()),
                ..self.package.clone()
            },
            confirmation: self.confirmation.clone(),
            dry_run: self.dry_run,
            follow: self.follow,
        }
    }

    fn list_jobs(&self, context: &CliContext) -> anyhow::Result<Outcome> {
        let workspace = require_cargo_workspace()?;
        let bin = self.package.bin.as_deref();
        let run_program = Self::program_run(context.suggester());
        Ok(describe(context.terminal(), &workspace, bin, &run_program)?
            .definitions
            .into())
    }

    /// Queue the workspace's program on `group`, with the arguments given after `--`.
    fn queue_workspace(
        &self,
        group: &str,
        selection: &ProjectSelection,
        context: &CliContext,
    ) -> anyhow::Result<Outcome> {
        let workspace = require_cargo_workspace()?;
        let run = self.remote_run(group, job_command(&self.forwarded), None);
        remote::queue(run, &workspace, selection, context)
    }

    /// Run `job` of the workspace binary with its input, on this machine or with --remote.
    fn run_job(
        &self,
        job: &str,
        selection: &ProjectSelection,
        context: &CliContext,
    ) -> anyhow::Result<Outcome> {
        let terminal = context.terminal();
        let workspace = require_cargo_workspace()?;
        let run_program = Self::program_run(context.suggester());
        let bin = self.package.bin.as_deref();
        let described = describe(terminal, &workspace, bin, &run_program)?;
        let definition = find_job(&described.definitions, job)?;
        let start = match &self.like {
            Some(experiment) => recorded_input(selection, experiment, context)?,
            None => definition.input_example.clone().unwrap_or(Value::Null),
        };
        let job_help = Self::flags_help(context.suggester(), job);
        let input = self.resolve_input(definition, start, terminal, &job_help)?;

        match &self.remote {
            Some(group) => remote::queue(
                self.remote_run(
                    group,
                    job_invocation(job, &input)?,
                    Some(described.binary.name),
                ),
                &workspace,
                selection,
                context,
            ),
            None => {
                self.run_on_this_machine(job, &described, input, selection.optional()?, context)
            }
        }
    }

    /// Run `job` of the program with `input`, recording it on the Tracel Console when a
    /// project is selected and a credential is available, unless it is run `--offline`.
    fn run_on_this_machine(
        &self,
        job: &str,
        described: &Described,
        input: Value,
        project: Option<Project>,
        context: &CliContext,
    ) -> anyhow::Result<Outcome> {
        let terminal = context.terminal();
        let logged_in = !self.offline && project.is_some() && context.login().is_active()?;
        let (target, offline) = select_target(self.offline, project.is_some(), logged_in);
        if let Some(reason) = offline {
            terminal.info(&reason.note(context));
        }
        let mut env = sdk_environment(&context.environment(), project.as_ref());
        env.push(("TRACEL_TARGET", target.as_str().to_string()));
        let input_json = serde_json::to_string(&input)?;
        let exit = launch(Launch {
            program: &described.program,
            job,
            input: &input_json,
            env,
            stdout: context.output().child_stdout(),
        })?;
        terminal.program_ended(exit.stopped);
        if let Some(error) = exit_error(job, &exit) {
            return Err(error.into());
        }
        let run = JobRun {
            job: job.to_string(),
            input,
            target,
            exit_code: exit.status.code(),
        };
        Ok(FlowResult::new(run, format!("Job '{job}' completed.")).into())
    }

    /// Resolve the input job `definition` runs with from `start`, with the configs, job
    /// flags and assignments of the arguments, and check it against the job's schema. An
    /// input the schema rejects stops the run; a schema that can't be used is only warned
    /// about.
    fn resolve_input(
        &self,
        definition: &JobDefinition,
        start: Value,
        terminal: &Terminal,
        job_help: &str,
    ) -> anyhow::Result<Value> {
        let configs = self
            .configs
            .iter()
            .map(|path| input::read_config(path))
            .collect::<Result<Vec<_>, _>>()?;
        let input = input::resolve(
            definition,
            start,
            &configs,
            &self.job_flags.arguments,
            &self.assignments,
            job_help,
        )?;
        let job = &definition.name;
        if let Some(schema) = &definition.input_schema {
            match input::violations(schema, &input) {
                Ok(violations) if violations.is_empty() => {}
                Ok(violations) => {
                    return Err(input::invalid_input(job, &violations, job_help).into());
                }
                Err(error) => terminal.warning(&format!(
                    "Can't check the input of job '{job}' against its schema: {error}"
                )),
            }
        }
        Ok(input)
    }
}

impl RunJob {
    /// The command that runs the workspace's program with its own arguments.
    fn program_run(suggester: &Suggester) -> String {
        format!("{} -- <args>", suggester.command::<Self>(&[]))
    }

    /// The command that shows the flags of job `job`.
    fn flags_help(suggester: &Suggester, job: &str) -> String {
        suggester.command::<Self>(&[job, "--help"])
    }
}

impl Render for DefinitionsFile {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["NAME", "DESCRIPTION"])
            .shrink("DESCRIPTION")
            .rows(self.jobs.iter().map(|job| {
                [
                    job.name.clone(),
                    job.description.clone().unwrap_or_default(),
                ]
            }))
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(list_summary(
            self.jobs.len(),
            self.jobs.len() as u64,
            ["job", "jobs"],
            "The program defines no jobs.",
        ))
    }
}

/// The data of a local job run.
#[derive(Serialize)]
struct JobRun {
    job: String,
    input: Value,
    target: Target,
    exit_code: Option<i32>,
}

/// Read the input the experiment `selector` names recorded, from the Tracel Console's
/// answer about the project `selection` selects, which it needs.
fn recorded_input(
    selection: &ProjectSelection,
    selector: &ExperimentSelector,
    context: &CliContext,
) -> anyhow::Result<Value> {
    let console = selection.required(context)?.connect(context)?;
    let experiment = selector.find(&console)?;
    Ok(recorded(experiment.experiment_num, experiment.config)?)
}

/// Take the input experiment `num` recorded as `config`, which is `null` when it
/// recorded none.
fn recorded(num: i32, config: Value) -> Result<Value, CliError> {
    if config.is_null() {
        return Err(CliError::new(
            ErrorKind::NotFound,
            format!("Experiment {num} recorded no input."),
        )
        .with_hint("Leave out --like to start from the job's example input."));
    }
    Ok(config)
}

/// The command line of the program for `job` with `input`, as a job on a compute provider
/// runs it.
fn job_invocation(job: &str, input: &Value) -> anyhow::Result<String> {
    Ok(job_command(&[
        job.to_string(),
        serde_json::to_string(input)?,
    ]))
}

/// Run `cargo run --release` with the arguments given after `--`: its output and exit
/// code are the command's.
fn run_program(
    forwarded: &[String],
    selection: &ProjectSelection,
    context: &CliContext,
) -> anyhow::Result<Outcome> {
    hand_over(program_command(forwarded, selection, context)).map(|()| Outcome::streamed())
}

/// `cargo run --release` with the arguments given after `--`. The program reads the
/// project that the environment and `tracel.toml` name by itself, so only the one
/// `--project` names is handed to it.
fn program_command(
    forwarded: &[String],
    selection: &ProjectSelection,
    context: &CliContext,
) -> std::process::Command {
    let mut cmd = cargo_command();
    cmd.arg("run").arg("--release");
    cmd.envs(sdk_environment(
        &context.environment(),
        selection.to_flag_project().as_ref(),
    ));
    if !forwarded.is_empty() {
        cmd.arg("--");
        cmd.args(forwarded);
    }
    cmd
}

/// List the variables that name the Tracel Console and the project to the SDK.
fn sdk_environment(env: &Env, project: Option<&Project>) -> Vec<(&'static str, String)> {
    let mut variables = vec![("TRACEL_ENV", environment::sdk_value(env))];
    if let Some(project) = project {
        variables.push(("TRACEL_NAMESPACE", project.namespace.clone()));
        variables.push(("TRACEL_PROJECT", project.name.clone()));
    }
    variables
}

/// Replace this process with `cmd`. `cargo run` does the same with the program it
/// builds, so a signal sent to `tracel` reaches the program instead of orphaning it.
#[cfg(unix)]
fn hand_over(mut cmd: std::process::Command) -> anyhow::Result<()> {
    use std::os::unix::process::CommandExt;

    Err(cmd.exec()).context("Can't run `cargo run`")
}

/// Windows can't replace a process, so wait for the child and exit with its code.
#[cfg(not(unix))]
fn hand_over(mut cmd: std::process::Command) -> anyhow::Result<()> {
    let status = cmd.status().context("Can't run `cargo run`")?;
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;
    use rstest::rstest;
    use serde_json::json;

    use super::*;
    use crate::cli::CliArgs;
    use crate::commands;
    use crate::context::PlaceFlags;
    use crate::error::{ErrorReport, classify};
    use crate::test_support::{
        JOB_HELP, context, failure, invocation, job, parsed, quiet_terminal, suggested,
    };

    /// Writes the commands that a command run with no flags suggests.
    fn suggester() -> Suggester {
        commands::suggester(PlaceFlags::default())
    }

    #[test]
    fn given_an_input_its_schema_rejects_when_resolving_it_then_the_run_stops() {
        let schema = json!({"type": "object", "properties": {"epochs": {"minimum": 0}}});
        let train = job("train", Some(schema), Some(json!({"epochs": 3})));
        let run = parsed::<RunJob>(&["run", "train", "--set", "epochs=-1"]);

        let error = run
            .resolve_input(&train, json!({"epochs": 3}), &quiet_terminal(), JOB_HELP)
            .unwrap_err();

        assert_eq!(classify(&error), ErrorKind::Usage);
    }

    #[test]
    fn given_a_schema_that_cannot_check_inputs_when_resolving_the_input_then_it_is_used_unchecked()
    {
        let train = job(
            "train",
            Some(json!({"type": 5})),
            Some(json!({"epochs": 3})),
        );
        let run = parsed::<RunJob>(&["run", "train"]);

        let input = run.resolve_input(&train, json!({"epochs": 3}), &quiet_terminal(), JOB_HELP);

        assert_eq!(input.unwrap(), json!({"epochs": 3}));
    }

    #[test]
    fn given_an_experiment_that_recorded_no_input_when_starting_like_it_then_it_is_not_found() {
        let error = recorded(7, Value::Null).unwrap_err();

        assert_eq!(error.kind, ErrorKind::NotFound);
    }

    #[rstest]
    #[case::list(&["run", "--list"], Layout::Read)]
    #[case::job(&["run", "train"], Layout::flow("Run job 'train'"))]
    #[case::remote_job(&["run", "train", "--remote", "gpu"], Layout::flow("Run job 'train' on gpu"))]
    #[case::remote_workspace(&["run", "--remote", "gpu"], Layout::flow("Run the workspace on gpu"))]
    #[case::program(&["run", "--", "--epochs", "1"], Layout::Bare)]
    fn given_what_to_run_when_choosing_the_layout_then_only_a_program_draws_nothing(
        #[case] args: &[&str],
        #[case] expected: Layout,
    ) {
        let layout = parsed::<RunJob>(args).layout();

        assert_eq!(layout, expected);
    }

    #[test]
    fn given_help_after_the_double_dash_when_asking_run_for_its_help_then_it_is_left_to_the_program()
     {
        let help = invocation(&["run", "--", "--help"]).help(
            &CliArgs::command(),
            &quiet_terminal(),
            &suggester(),
        );

        assert!(help.is_none());
    }

    #[test]
    fn given_no_job_when_asking_run_for_its_help_then_it_is_the_run_command_with_its_flags() {
        let help = invocation(&["run", "--help"])
            .help(&CliArgs::command(), &quiet_terminal(), &suggester())
            .unwrap()
            .unwrap();

        let flags: Vec<&str> = help
            .get_arguments()
            .filter_map(|argument| argument.get_long())
            .collect();
        assert_eq!(help.get_name(), "run");
        assert!(flags.contains(&"list"), "{flags:?}");
    }

    #[test]
    fn given_no_mode_and_no_terminal_when_queuing_a_run_then_it_needs_a_mode_before_a_confirmation()
    {
        let error = failure(&["run", "--remote", "gpu"]);

        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::Usage);
        assert_eq!(report.message, "Packaging needs a mode.");
    }

    #[test]
    fn given_a_mode_and_no_terminal_when_queuing_a_run_without_yes_then_it_needs_a_confirmation() {
        let error = failure(&["run", "--remote", "gpu", "--mode", "source"]);

        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::ConfirmationRequired);
        assert_eq!(
            report.message,
            "Queueing a job on 'gpu' needs confirmation."
        );
        assert_eq!(report.hint, Some("Pass --yes to queue it without asking."));
    }

    #[test]
    fn given_flags_that_say_where_to_work_when_suggesting_how_to_run_the_program_then_they_come_before_its_arguments()
     {
        let context = context(&["-C", "training", "--project", "alice/demo", "--dev"]);

        let command = RunJob::program_run(context.suggester());

        assert_eq!(
            command,
            "tracel run -C training --project alice/demo --dev -- <args>"
        );
        suggested(&command);
    }

    #[test]
    fn given_flags_that_say_where_to_work_when_suggesting_the_flags_of_a_job_then_the_command_repeats_them()
     {
        let context = context(&["-C", "training", "--project", "alice/demo", "--dev"]);

        let command = RunJob::flags_help(context.suggester(), "train");

        assert_eq!(
            command,
            "tracel run train --help -C training --project alice/demo --dev"
        );
        suggested(&command);
    }
}

#[cfg(test)]
mod needs_project;
