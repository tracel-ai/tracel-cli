use std::time::Duration;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use tracel_client::console::metabolic::{
    IssuedMetabolicNodeEnrollmentTokenResponse, MetabolicNodeResponse,
};

use super::enrollment::wait_for_machine;
use super::name_refusal::explain_refusal;
use super::wait::online_text;
use super::waiting::{Goal, Waiter};
use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::context::{CliContext, quote};
use crate::error::{CliError, ErrorKind};
use crate::ui::{FlowResult, Layout, when};

const INSTALLER_PATH: &str = "v1/metabolic-node/install";
const TOKEN_VARIABLE: &str = "METABOLIC_NODE_ENROLLMENT_TOKEN";
const INTERVAL: Duration = Duration::from_secs(5);

/// Add a node to the cluster
///
/// It shows the command to run on the machine, one for Linux or macOS and one for Windows, and
/// waits until the machine has joined and its node is online. That command installs the node
/// program and runs the node in the foreground, so the machine's terminal has to stay open.
///
/// The command to run holds a token that lets one machine join, for 15 minutes. It is shown on
/// your terminal. Without one, `metabolic nodes add` fails with `USAGE` before it creates a
/// token, unless `--show-secret` says to print it.
///
/// Stopping the wait leaves the token as it is, and `metabolic nodes wait` waits for the node
/// again. It fails with `FAILED` when the token expires or is cancelled before a machine joins.
#[derive(Args, Debug)]
pub struct AddNode {
    /// The name the node will have
    #[arg(value_name = "NAME", value_parser = NonEmptyStringValueParser::new())]
    pub name: String,
    /// Print the command to run on the machine, and the token it holds, without a terminal
    #[arg(long)]
    pub show_secret: bool,
}

impl Command for AddNode {
    const NAME: &'static str = "add";
    const EFFECT: Effect = Effect::Write;
    type Scope = Project;
    type Output = FlowResult<MetabolicNodeResponse>;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Add node '{}'", self.name))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let terminal = context.terminal();
        if !self.show_secret && !terminal.is_interactive() {
            return Err(nobody_to_show().into());
        }
        let cluster = ProjectCluster::find(project, context)?;
        let issued = cluster
            .issue_enrollment_token(&self.name)
            .map_err(|error| explain_refusal(error, &self.name, cluster.project(), context))?;
        terminal.instruct(&instructions(&issued, context));

        let node_id = wait_for_machine(&cluster, &issued, context)?;
        terminal.step(&format!("{} joined the cluster.", self.name));

        let node = Waiter::new(&cluster, Goal::Online, INTERVAL, None)
            .wait(&node_id, &self.name, context)?;
        let summary = online_text(&node);
        Ok(FlowResult::new(node, summary))
    }
}

/// The error for a command that nobody would see, since there is no terminal to show it on.
fn nobody_to_show() -> CliError {
    CliError::new(
        ErrorKind::Usage,
        "Adding a node shows a command that holds a secret, and there is no terminal to show it on.",
    )
    .with_hint("Run it in a terminal, or pass --show-secret to print it.")
}

/// What to do on the machine for it to join with the `issued` token.
fn instructions(
    issued: &IssuedMetabolicNodeEnrollmentTokenResponse,
    context: &CliContext,
) -> String {
    let token = issued.secret.as_str();
    format!(
        "Run this on the machine, and keep its terminal open.\n\
         \n\
         Linux or macOS:\n\
         {}\n\
         \n\
         Windows, in PowerShell:\n\
         {}\n\
         \n\
         It works for one machine, until {}.",
        shell_command(&installer_url("sh", context), token),
        powershell_command(&installer_url("ps1", context), token),
        when(&issued.expires_at),
    )
}

/// Where the Tracel Console serves the script that installs a node, the one with `extension`.
fn installer_url(extension: &str, context: &CliContext) -> String {
    let api = context.api_url();
    format!(
        "{}/{INSTALLER_PATH}.{extension}",
        api.as_str().trim_end_matches('/')
    )
}

fn shell_command(installer: &str, token: &str) -> String {
    format!(
        "curl -fsSL {} | {TOKEN_VARIABLE}={} sh",
        quote(installer),
        quote(token)
    )
}

fn powershell_command(installer: &str, token: &str) -> String {
    let quote = |text: &str| format!("'{}'", text.replace('\'', "''"));
    format!(
        "$env:{TOKEN_VARIABLE}={}; irm {} | iex",
        quote(token),
        quote(installer)
    )
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::metabolic::EnrollmentTokenSecret;

    use super::*;
    use crate::error::classify;
    use crate::test_support::{context, failure};

    #[test]
    fn given_no_terminal_when_adding_a_node_then_it_is_a_usage_error_before_a_login() {
        let error = failure(&[
            "metabolic",
            "nodes",
            "add",
            "gpu-1",
            "--project",
            "acme/chat",
        ]);

        assert_eq!(classify(&error), ErrorKind::Usage);
    }

    #[rstest]
    #[case::linux_or_macos(
        "curl -fsSL https://console.tracel.ai/api/v1/metabolic-node/install.sh \
         | METABOLIC_NODE_ENROLLMENT_TOKEN=k3x9Qm2v sh"
    )]
    #[case::windows(
        "$env:METABOLIC_NODE_ENROLLMENT_TOKEN='k3x9Qm2v'; \
         irm 'https://console.tracel.ai/api/v1/metabolic-node/install.ps1' | iex"
    )]
    fn given_a_token_when_saying_what_to_run_then_each_system_has_its_command_on_one_line(
        #[case] command: &str,
    ) {
        let issued = IssuedMetabolicNodeEnrollmentTokenResponse {
            id: "token-1".into(),
            node_name: "gpu-1".into(),
            expires_at: "2026-12-16T14:32:00.000Z".into(),
            secret: EnrollmentTokenSecret::new("k3x9Qm2v"),
        };

        let instructions = instructions(&issued, &context(&[]));

        assert!(
            instructions.lines().any(|line| line == command),
            "{instructions}"
        );
    }

    #[rstest]
    #[case::production(&[], "https://console.tracel.ai/api/v1/metabolic-node/install.sh")]
    #[case::development(&["--dev"], "http://localhost:9001/v1/metabolic-node/install.sh")]
    fn given_the_console_in_use_when_asking_where_the_installer_is_then_it_is_served_by_that_console(
        #[case] flags: &[&str],
        #[case] expected: &str,
    ) {
        let url = installer_url("sh", &context(flags));

        assert_eq!(url, expected);
    }

    #[cfg(unix)]
    #[rstest]
    #[case::plain("k3x9Qm2v7B4n8C1z6W5x0R3t9Y2u7I4o1")]
    #[case::with_a_quote("it's")]
    #[case::with_the_shell_at_work("$(echo hi); `id` \"x\" $HOME & *")]
    fn given_a_token_when_the_shell_runs_the_command_then_the_installer_gets_it_as_it_is(
        #[case] token: &str,
    ) {
        let command = shell_command("https://console.example/install.sh", token);
        let curl = r#"curl() { echo 'printf %s "$METABOLIC_NODE_ENROLLMENT_TOKEN"'; }"#;

        let output = std::process::Command::new("sh")
            .args(["-c", &format!("{curl}\n{command}")])
            .output()
            .unwrap();

        assert_eq!(String::from_utf8(output.stdout).unwrap(), token);
    }

    #[test]
    fn given_a_token_with_a_quote_when_writing_the_powershell_command_then_the_quote_is_doubled() {
        let command = powershell_command("https://console.example/install.ps1", "it's");

        assert!(command.contains("='it''s';"), "{command}");
    }
}
