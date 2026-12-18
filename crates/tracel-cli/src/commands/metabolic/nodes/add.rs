use std::io;
use std::path::Path;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;
use tracel_client::console::metabolic::IssuedMetabolicNodeEnrollmentTokenResponse;

use super::name_refusal::explain_refusal;
use super::wait::WaitForNode;
use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::context::{CliContext, quote};
use crate::error::{CliError, ErrorKind};
use crate::secret::{DeliveredSecret, SecretDelivery};
use crate::ui::{Human, Layout, Outcome, Render, when};

const INSTALLER_PATH: &str = "v1/metabolic-node/install.sh";
const TOKEN_VARIABLE: &str = "METABOLIC_NODE_ENROLLMENT_TOKEN";

/// Add a node and save its install script
///
/// The install script is a short shell script that holds the node's enrollment token and runs
/// the installer the Tracel Console serves. It fails when the installer can't be downloaded, and
/// runs none of one that was only partly downloaded. Running it on the machine installs the node
/// program and enrolls the node, then keeps it running in the foreground, so keep that session
/// open and follow the enrollment from another terminal with `metabolic nodes wait`. The token
/// works for 15 minutes and enrolls one machine.
///
/// Run the script with `ssh <machine> sh < <file>`, or without a file with
/// `tracel metabolic nodes add gpu-1 --show-secret --output human | ssh <machine> sh`. Without
/// `--output human`, what goes down the pipe is JSON.
#[derive(Args, Debug)]
#[command(
    mut_arg("secret_file", |file| file
        .help("Write the install script to a new file, readable only by you on Unix")),
    mut_arg("show_secret", |show| show.help("Print the install script"))
)]
pub struct AddNode {
    /// The name the node will have
    #[arg(value_name = "NAME", value_parser = NonEmptyStringValueParser::new())]
    pub name: String,
    #[command(flatten)]
    pub secret: SecretDelivery,
}

/// The token that was issued, and where the install script that holds it went.
#[derive(Serialize)]
pub struct NodeAdded {
    pub name: String,
    pub token_id: String,
    pub expires_at: String,
    #[serde(flatten)]
    pub secret: DeliveredSecret,
}

impl AddNode {
    /// The command that gets a new token for the node `name`, over the script an earlier one
    /// left.
    pub fn again(name: &str, context: &CliContext) -> String {
        let file = format!("{name}.sh");
        context.command::<Self>(&[name, "--secret-file", &file, "--force"])
    }
}

impl Render for NodeAdded {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        self.secret.render(out)
    }
}

impl Command for AddNode {
    const NAME: &'static str = "add";
    const EFFECT: Effect = Effect::Write;
    const RETURNS: &'static str = "The new node's `name`, `token_id` and `expires_at`, the `secret_file` when the install script went to a file, and the `secret`, which is the install script, with `--show-secret`.";
    type Scope = Project;
    type Output = Outcome;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Add node '{}'", self.name))
    }

    fn check(&self) -> Result<(), CliError> {
        self.secret.check()
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Outcome> {
        let delivery = self.secret.stage()?;
        let cluster = ProjectCluster::find(project, context)?;
        let issued = cluster
            .issue_enrollment_token(&self.name)
            .map_err(|error| explain_refusal(error, &self.name, cluster.project(), context))?;
        let script = install_script(&installer_url(context), issued.secret.as_str());
        let delivered = delivery.deliver_or_explain(&script, context, |cause, shown| {
            secret_lost(&issued, cause, shown, context)
        })?;
        let file = delivered
            .secret_file
            .as_deref()
            .map(|file| context.path_as_typed(file));
        let summary = summary(&issued, file.as_deref());
        let next_steps = next_steps(&issued.node_name, file.as_deref(), context);
        let added = NodeAdded {
            name: issued.node_name,
            token_id: issued.id,
            expires_at: issued.expires_at,
            secret: delivered,
        };
        Ok(Outcome::from(added)
            .ending_on(summary)
            .followed_by(next_steps))
    }
}

/// Where the Tracel Console serves the script that installs a node.
fn installer_url(context: &CliContext) -> String {
    let api = context.api_url();
    format!("{}/{INSTALLER_PATH}", api.as_str().trim_end_matches('/'))
}

/// The script that installs a node and enrolls it with `token`, from the installer at
/// `installer`. It fails when the installer can't be downloaded, and runs none of one that
/// only partly was.
fn install_script(installer: &str, token: &str) -> String {
    format!(
        "#!/bin/sh\n\
         set -eu\n\
         {TOKEN_VARIABLE}={token}\n\
         export {TOKEN_VARIABLE}\n\
         installer=$(curl -fsSL {installer})\n\
         printf '%s\\n' \"$installer\" | sh",
        token = quote(token),
        installer = quote(installer),
    )
}

/// What the command ends on: the node that can enroll, until when, and the file its install
/// script is in.
fn summary(issued: &IssuedMetabolicNodeEnrollmentTokenResponse, file: Option<&Path>) -> String {
    let enrolling = format!(
        "{} can enroll until {}.",
        issued.node_name,
        when(&issued.expires_at)
    );
    match file {
        Some(path) => format!("{enrolling} Its install script is in {}.", path.display()),
        None => enrolling,
    }
}

/// The commands that come next: running the script on the machine, when it is in a file,
/// and following the enrollment.
fn next_steps(node: &str, file: Option<&Path>, context: &CliContext) -> Vec<String> {
    let run = file.map(|path| {
        let path = path.to_string_lossy();
        format!("ssh MACHINE sh < {}", quote(&path))
    });
    let wait = context.command::<WaitForNode>(&[node]);
    run.into_iter().chain([wait]).collect()
}

/// The error for a token that was issued, but whose install script couldn't be saved, which
/// nothing can read again once it is no longer on screen.
fn secret_lost(
    issued: &IssuedMetabolicNodeEnrollmentTokenResponse,
    error: &io::Error,
    shown: bool,
    context: &CliContext,
) -> CliError {
    let again = AddNode::again(&issued.node_name, context);
    let advice = match shown {
        true => format!(
            "The install script was printed above and can't be shown again. Save it, or run \
             `{again}` for a new one. The token expires at {}.",
            when(&issued.expires_at)
        ),
        false => format!(
            "The install script can't be shown again. Run `{again}` for a new one. The token \
             expires at {}.",
            when(&issued.expires_at)
        ),
    };
    CliError::new(
        ErrorKind::Internal,
        format!(
            "Issued a token for '{}', but its install script couldn't be saved: {error}",
            issued.node_name
        ),
    )
    .with_hint(advice)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::metabolic::EnrollmentTokenSecret;

    use super::*;
    use crate::error::{ErrorReport, classify};
    use crate::test_support::{context, failure};

    const INSTALLER: &str = "https://console.example/api/v1/metabolic-node/install.sh";

    fn issued(name: &str) -> IssuedMetabolicNodeEnrollmentTokenResponse {
        IssuedMetabolicNodeEnrollmentTokenResponse {
            id: "token-1".into(),
            node_name: name.into(),
            expires_at: "2026-12-16T14:32:00.000Z".into(),
            secret: EnrollmentTokenSecret::new("k3x9Qm2v7B4n8C1z6W5x0R3t9Y2u7I4o1"),
        }
    }

    #[test]
    fn given_no_place_for_the_script_when_adding_a_node_then_it_is_a_usage_error_before_a_login() {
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

    #[test]
    fn given_a_script_file_that_exists_when_adding_a_node_then_it_conflicts_before_a_login() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("gpu-1.sh");
        std::fs::write(&path, "kept").unwrap();

        let error = failure(&[
            "metabolic",
            "nodes",
            "add",
            "gpu-1",
            "--project",
            "acme/chat",
            "--secret-file",
            path.to_str().unwrap(),
        ]);

        assert_eq!(classify(&error), ErrorKind::Conflict);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "kept");
    }

    /// Run the install script with `curl` as a shell function that does `download`.
    #[cfg(unix)]
    fn run_script(download: &str) -> std::process::Output {
        let script = install_script(INSTALLER, "the-token");
        std::process::Command::new("sh")
            .args(["-c", &format!("curl() {{ {download}; }}\n{script}")])
            .output()
            .unwrap()
    }

    #[cfg(unix)]
    #[test]
    fn given_an_installer_that_downloads_when_running_the_install_script_then_it_runs_with_the_token()
     {
        let output = run_script(r#"echo 'printf %s "$METABOLIC_NODE_ENROLLMENT_TOKEN"'"#);

        assert!(output.status.success());
        assert_eq!(String::from_utf8(output.stdout).unwrap(), "the-token");
    }

    #[cfg(unix)]
    #[test]
    fn given_an_installer_that_cannot_be_downloaded_when_running_the_install_script_then_it_fails_and_runs_none_of_it()
     {
        let output = run_script("echo 'echo partial'; return 22");

        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }

    #[cfg(unix)]
    #[rstest]
    #[case::plain("k3x9Qm2v7B4n8C1z6W5x0R3t9Y2u7I4o1")]
    #[case::with_a_quote("it's")]
    #[case::with_the_shell_at_work("$(echo hi); `id` \"x\" $HOME & *")]
    #[case::with_a_new_line("one\ntwo")]
    fn given_a_token_when_the_shell_reads_the_install_script_then_the_variable_holds_it_as_it_is(
        #[case] token: &str,
    ) {
        let script = install_script(INSTALLER, token);
        let up_to_the_installer = script.split_once("installer=").unwrap().0;
        let printing = format!("{up_to_the_installer}printf %s \"${TOKEN_VARIABLE}\"");

        let output = std::process::Command::new("sh")
            .args(["-c", &printing])
            .output()
            .unwrap();

        assert_eq!(String::from_utf8(output.stdout).unwrap(), token);
    }

    #[rstest]
    #[case::production(&[], "https://console.tracel.ai/api/v1/metabolic-node/install.sh")]
    #[case::development(&["--dev"], "http://localhost:9001/v1/metabolic-node/install.sh")]
    fn given_the_console_in_use_when_asking_where_the_installer_is_then_it_is_served_by_that_console(
        #[case] flags: &[&str],
        #[case] expected: &str,
    ) {
        let url = installer_url(&context(flags));

        assert_eq!(url, expected);
    }

    #[rstest]
    #[case::in_a_file(Some("gpu-1.sh"), &["ssh MACHINE sh < gpu-1.sh", "tracel metabolic nodes wait gpu-1"])]
    #[case::on_screen(None, &["tracel metabolic nodes wait gpu-1"])]
    fn given_where_the_script_went_when_listing_what_comes_next_then_it_is_run_on_the_machine_before_waiting(
        #[case] file: Option<&str>,
        #[case] expected: &[&str],
    ) {
        let steps = next_steps("gpu-1", file.map(Path::new), &context(&[]));

        assert_eq!(steps, expected);
    }

    #[rstest]
    #[case::where_it_was_typed(&[], "gpu-1.sh")]
    #[case::after_changing_folder(&["-C", "work"], "work/gpu-1.sh")]
    fn given_the_folder_the_command_ran_in_when_naming_the_script_then_it_is_from_where_it_was_typed(
        #[case] flags: &[&str],
        #[case] expected: &str,
    ) {
        let path = context(flags).path_as_typed(Path::new("gpu-1.sh"));

        assert_eq!(path, Path::new(expected));
    }

    #[rstest]
    #[case::printed(true, "printed above")]
    #[case::not_printed(false, "can't be shown again. Run")]
    fn given_a_script_that_could_not_be_saved_when_saying_so_then_the_hint_says_whether_it_was_printed(
        #[case] shown: bool,
        #[case] expected: &str,
    ) {
        let unsaved = io::Error::other("disk full");

        let error = anyhow::Error::new(secret_lost(
            &issued("gpu-1"),
            &unsaved,
            shown,
            &context(&[]),
        ));

        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::Internal);
        assert!(report.hint.unwrap().contains(expected));
    }

    #[rstest]
    #[case::in_a_file(Some("gpu-1.sh"), true)]
    #[case::on_screen(None, false)]
    fn given_where_the_script_went_when_summing_up_then_it_names_the_node_and_any_file(
        #[case] file: Option<&str>,
        #[case] names_a_file: bool,
    ) {
        let summary = summary(&issued("gpu-1"), file.map(Path::new));

        assert!(summary.starts_with("gpu-1 can enroll until "), "{summary}");
        assert_eq!(
            summary.ends_with("Its install script is in gpu-1.sh."),
            names_a_file,
            "{summary}"
        );
    }

    #[rstest]
    #[case::printed(true)]
    #[case::not_printed(false)]
    fn given_a_script_that_could_not_be_saved_when_saying_so_then_the_command_it_suggests_has_somewhere_to_put_the_next(
        #[case] shown: bool,
    ) {
        let unsaved = io::Error::other("disk full");

        let error = anyhow::Error::new(secret_lost(
            &issued("gpu-1"),
            &unsaved,
            shown,
            &context(&[]),
        ));

        let hint = ErrorReport::new(&error).hint.unwrap().to_string();
        assert!(
            hint.contains("tracel metabolic nodes add gpu-1 --secret-file gpu-1.sh --force"),
            "{hint}"
        );
    }
}
