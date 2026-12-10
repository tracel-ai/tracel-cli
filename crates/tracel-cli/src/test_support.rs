//! Helpers shared by the tests of several modules.

use serde_json::Value;
use tracel_client::error::ApiErrorBody;
use tracel_client::{ApiErrorCode, ClientError};
use tracel_job::JobDefinition;

use crate::cli::{Chosen, CliArgs, Commands};
use crate::console::Login;
use crate::context::CliContext;
use crate::environment;
use crate::ui::{self, Format, Human, Layout, Output, Place, Render, Terminal};

/// Parse `tracel` with `args`, as the shell would pass them.
pub fn parse(args: &[&str]) -> Result<CliArgs, clap::Error> {
    CliArgs::try_parse_args(std::iter::once("tracel").chain(args.iter().copied()))
}

/// The command `args` name, which must parse.
pub fn chosen(args: &[&str]) -> Chosen {
    parse(args)
        .unwrap_or_else(|error| panic!("{args:?} don't parse: {error}"))
        .command
        .unwrap_or_else(|| panic!("{args:?} name no command"))
}

/// The command `args` name, which must parse and not be in the tree.
pub fn command(args: &[&str]) -> Commands {
    match chosen(args) {
        Chosen::Enum(command) => command,
        Chosen::Tree(command) => panic!("{args:?} name {command:?}, which is in the tree"),
    }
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

/// A terminal that never draws or asks: JSON output, and `--no-input`.
pub fn quiet_terminal() -> Terminal {
    quiet_channels().1
}

/// What a command runs with when `flags` say where it works, with no terminal and no
/// login.
pub fn context(flags: &[&str]) -> CliContext {
    let args = parse(flags).unwrap_or_else(|error| panic!("{flags:?} don't parse: {error}"));
    let environment = environment::resolve(args.dev, args.staging, None)
        .expect("a flag names a known environment");
    let place_flags = args.place_flags();
    let login = Login::none(environment.clone());
    let (output, terminal) = quiet_channels();
    CliContext::new(
        terminal,
        output,
        environment,
        args.project,
        place_flags,
        login,
    )
}

/// Run `tracel` with `args`, with no terminal and no login, and return the error it stops
/// on.
pub fn failure(args: &[&str]) -> anyhow::Error {
    let context = context(args);
    let command = chosen(args).prepare(context.project());
    match command.run(context) {
        Ok(_) => panic!("{args:?} succeeded"),
        Err(error) => error,
    }
}

fn quiet_channels() -> (Output, Terminal) {
    ui::channels(Format::Json, true, Layout::Bare, Place::default())
}
