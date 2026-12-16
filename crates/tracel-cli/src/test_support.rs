//! Helpers shared by the tests of several modules.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use serde_json::Value;
use tracel_client::console::project::request::{ProjectType, Visibility};
use tracel_client::console::project::response::ProjectResponse;
use tracel_client::error::ApiErrorBody;
use tracel_client::{ApiErrorCode, ClientError};
use tracel_job::JobDefinition;

use crate::cli::CliArgs;
use crate::command::{Command, Invocation, Project, ScopeFlags};
use crate::commands;
use crate::console::{Login, Resource};
use crate::context::CliContext;
use crate::environment;
use crate::error::ErrorReport;
use crate::ui::{self, Format, Human, Layout, Output, Place, Render, Terminal};
use crate::workspace::{ProjectContext, ProjectSource, parse_project};

/// Parse `tracel` with `args`, as the shell would pass them.
pub fn parse(args: &[&str]) -> Result<CliArgs, clap::Error> {
    CliArgs::try_parse_args(std::iter::once("tracel").chain(args.iter().copied()))
}

/// The command `C`, as `tracel` reads it from `args`, which name it, with the flags of a
/// job when it takes them.
pub fn parsed<C: Command>(args: &[&str]) -> C {
    let args: Vec<OsString> = std::iter::once("tracel")
        .chain(args.iter().copied())
        .map(OsString::from)
        .collect();
    let mut tracel = CliArgs::command_for(&args)
        .try_get_matches_from(&args)
        .unwrap_or_else(|error| panic!("{args:?} don't parse: {error}"));
    let (name, mut matches) = tracel.remove_subcommand().expect("they name a command");
    assert_eq!(name, C::NAME, "{args:?} name another command");
    C::from_arg_matches_mut(&mut matches).expect("its own arguments make it")
}

/// The command `args` name, which must parse.
pub fn invocation(args: &[&str]) -> Invocation {
    parse(args)
        .unwrap_or_else(|error| panic!("{args:?} don't parse: {error}"))
        .command
        .unwrap_or_else(|| panic!("{args:?} name no command"))
}

/// The plain text of a result, without its summary.
pub fn plain(result: &impl Render) -> String {
    let mut text = Vec::new();
    result
        .render(&mut Human::plain(&mut text, None))
        .expect("writing to memory succeeds");
    String::from_utf8(text).expect("results are UTF-8")
}

/// A job named `name`, with no description, and with an input schema and an example
/// input when given.
pub fn job(name: &str, input_schema: Option<Value>, input_example: Option<Value>) -> JobDefinition {
    JobDefinition {
        name: name.to_string(),
        description: None,
        input_schema,
        input_example,
    }
}

/// The Tracel Console's answer to a request it turned down with `status` and `code`.
pub fn api_error(status: u16, code: ApiErrorCode) -> ClientError {
    ClientError::ApiError {
        status: status.try_into().expect("a status is a valid HTTP status"),
        body: ApiErrorBody {
            code,
            message: "from the server".into(),
        },
    }
}

/// A command of type `C`, as `tracel` reads it from `args`, which are its own.
pub fn arguments<C: clap::Args>(args: &[&str]) -> C {
    let command = C::augment_args(clap::Command::new("command"));
    let matches = command
        .try_get_matches_from(std::iter::once("command").chain(args.iter().copied()))
        .unwrap_or_else(|error| panic!("{args:?} don't parse: {error}"));
    C::from_arg_matches(&matches).expect("its own arguments make it")
}

/// A Cargo workspace in a folder of its own, linked to `project`.
pub fn linked_workspace(project: &str) -> (tempfile::TempDir, ProjectContext) {
    let _stays = stays_in_place();
    let folder = tempfile::tempdir().unwrap();
    std::fs::create_dir(folder.path().join("src")).unwrap();
    std::fs::write(folder.path().join("src/lib.rs"), "").unwrap();
    let manifest = folder.path().join("Cargo.toml");
    std::fs::write(
        &manifest,
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    let linked = ProjectContext::link(parse_project(project).unwrap(), &manifest).unwrap();
    (folder, linked)
}

/// A private project of the Tracel Console, as it describes it.
pub fn project_response(namespace: &str, name: &str) -> ProjectResponse {
    ProjectResponse {
        project_name: name.into(),
        namespace_name: namespace.into(),
        namespace_type: "user".into(),
        description: String::new(),
        created_by: namespace.into(),
        created_at: String::new(),
        visibility: Visibility::Private,
        project_type: ProjectType::Mlops,
    }
}

/// A terminal that never draws or asks: JSON output, and `--no-input`.
pub fn quiet_terminal() -> Terminal {
    quiet_channels().1
}

/// What a command runs with when `flags` say where it works, with no terminal and no
/// login.
pub fn context(flags: &[&str]) -> CliContext {
    let args = parse(flags).unwrap_or_else(|error| panic!("{flags:?} don't parse: {error}"));
    context_of(&args)
}

fn context_of(args: &CliArgs) -> CliContext {
    let environment = environment::resolve(args.dev, args.staging, None)
        .expect("a flag names a known environment");
    let suggester = commands::suggester(args.place_flags()).with_samples();
    let login = Login::none(environment.clone());
    let (output, terminal) = quiet_channels();
    CliContext::new(terminal, output, environment, suggester, login)
}

/// The hint of the error that says alice/demo doesn't have `resource`, for a command run
/// with `--project alice/demo`.
pub fn missing_hint(resource: &Resource) -> String {
    let context = context(&["--project", "alice/demo"]);
    let demo = Project {
        namespace: "alice".into(),
        name: "demo".into(),
        source: ProjectSource::Flag,
    };
    let error = anyhow::Error::new(resource.missing_from(&demo, &context));
    let hint = ErrorReport::new(&error)
        .hint
        .expect("a missing resource says how to list them")
        .to_string();
    suggested(&hint);
    hint
}

/// Parse the `tracel` command that `text` quotes, or that it is, none of whose words needs
/// quotes.
pub fn suggested(text: &str) -> Invocation {
    let command = text.split('`').nth(1).unwrap_or(text);
    let words: Vec<&str> = command.split_whitespace().collect();
    assert_eq!(words.first(), Some(&"tracel"), "{text}");
    invocation(&words[1..])
}

/// How the tests' hints show the flags of job `train`.
pub const JOB_HELP: &str = "tracel run train --help";

/// Run `tracel` with `args`, with no terminal and no login, and return the error it stops
/// on. It waits while a [`WorkingFolder`] exists, since where it runs decides what it finds.
pub fn failure(args: &[&str]) -> anyhow::Error {
    let _stays = stays_in_place();
    failure_in_place(args)
}

/// Read by every test that runs a command where the tests run, and written by the one
/// test that changes the working directory.
static WORKING_DIRECTORY: RwLock<()> = RwLock::new(());

/// Keep the working directory where it is while the guard lives: no [`WorkingFolder`]
/// exists. A test that starts `cargo` without running a command through [`failure`] holds
/// it, since `cargo` fails to find the folder of a [`WorkingFolder`] that is gone by the time
/// it asks for it.
pub fn stays_in_place() -> RwLockReadGuard<'static, ()> {
    WORKING_DIRECTORY
        .read()
        .unwrap_or_else(PoisonError::into_inner)
}

fn failure_in_place(args: &[&str]) -> anyhow::Error {
    let parsed = parse(args).unwrap_or_else(|error| panic!("{args:?} don't parse: {error}"));
    let context = context_of(&parsed);
    let flags = ScopeFlags {
        project: parsed.project.as_ref(),
        link: &context.remedies().link,
    };
    let command = parsed
        .command
        .unwrap_or_else(|| panic!("{args:?} name no command"))
        .prepare(&flags);
    match command.run(context) {
        Ok(_) => panic!("{args:?} succeeded"),
        Err(error) => error,
    }
}

/// A folder that is the working directory until it is dropped, for the tests of what a
/// command finds where it runs. Only one exists at a time, and the tests that run a
/// command elsewhere wait for it.
pub struct WorkingFolder {
    folder: tempfile::TempDir,
    previous: PathBuf,
    _alone: RwLockWriteGuard<'static, ()>,
}

impl WorkingFolder {
    /// A folder with nothing in it, which no Cargo workspace holds.
    pub fn empty() -> Self {
        let alone = WORKING_DIRECTORY
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        let folder = tempfile::tempdir().unwrap();
        let previous = std::env::current_dir().unwrap();
        std::env::set_current_dir(folder.path()).unwrap();
        Self {
            folder,
            previous,
            _alone: alone,
        }
    }

    /// A folder that is a Cargo workspace of one package with a library.
    pub fn cargo_workspace() -> Self {
        Self::empty()
            .with_file(
                "Cargo.toml",
                "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
            )
            .with_file("src/lib.rs", "")
    }

    /// Write `contents` to the file `name` of the folder.
    pub fn with_file(self, name: &str, contents: &str) -> Self {
        let path = self.folder.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
        self
    }

    /// Run `tracel` with `args` in the folder, as [`failure`] does.
    pub fn failure(&self, args: &[&str]) -> anyhow::Error {
        failure_in_place(args)
    }
}

impl Drop for WorkingFolder {
    fn drop(&mut self) {
        std::env::set_current_dir(&self.previous).unwrap();
    }
}

fn quiet_channels() -> (Output, Terminal) {
    ui::channels(Format::Json, true, Layout::Bare, Place::default())
}
