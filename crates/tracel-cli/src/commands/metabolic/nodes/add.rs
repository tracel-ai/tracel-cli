use std::io;
use std::path::Path;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;
use tracel_client::console::metabolic::IssuedMetabolicNodeEnrollmentTokenResponse;
use tracel_client::{ApiErrorCode, ClientError};

use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::context::{CliContext, quote};
use crate::error::{CliError, ErrorKind};
use crate::secret::{DeliveredSecret, SecretDelivery};
use crate::ui::{Human, Layout, Outcome, Render, when};

const INSTALLER_PATH: &str = "v1/metabolic-node/install.sh";
const TOKEN_VARIABLE: &str = "METABOLIC_NODE_ENROLLMENT_TOKEN";

/// Enroll a machine as a node, and keep the install script that holds its token in a file
///
/// The script installs the node program on the machine and enrolls it, and then the node
/// runs in the foreground. Run it there with `ssh <machine> sh < <file>`, and follow the
/// enrollment from another terminal with `nodes wait`. The token expires after 15 minutes.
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

impl Render for NodeAdded {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        self.secret.render(out)
    }
}

impl Command for AddNode {
    const NAME: &'static str = "add";
    const EFFECT: Effect = Effect::Write;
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
        let delivered = delivery.deliver(&script).map_err(|unsaved| {
            let shown = unsaved.shown.print(context);
            secret_lost(&issued, &unsaved.cause, shown, context)
        })?;
        let summary = summary(&issued, delivered.secret_file.as_deref());
        let next_steps = next_steps(&issued.node_name, delivered.secret_file.as_deref(), context);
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
/// `installer`.
fn install_script(installer: &str, token: &str) -> String {
    format!(
        "#!/bin/sh\n\
         set -eu\n\
         {TOKEN_VARIABLE}={token}\n\
         export {TOKEN_VARIABLE}\n\
         curl -fsSL {installer} | sh",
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
    let wait = context.command(&["metabolic", "nodes", "wait", node]);
    run.into_iter().chain([wait]).collect()
}

/// Explain why the Tracel Console refused to issue a token for the node `name`, when the
/// refusal is about the name. Any other error stays as it is.
fn explain_refusal(
    error: anyhow::Error,
    name: &str,
    project: &Project,
    context: &CliContext,
) -> anyhow::Error {
    let refusal = match error.downcast_ref::<ClientError>() {
        Some(ClientError::ApiError { body, .. })
            if matches!(body.code, ApiErrorCode::MetabolicNodeNameTaken) =>
        {
            Some(
                CliError::new(
                    ErrorKind::Conflict,
                    format!("{project} already has a node named '{name}'."),
                )
                .with_hint(format!(
                    "Pick another name. The nodes are listed by `{}`.",
                    context.command(&["metabolic", "nodes", "list"])
                )),
            )
        }
        Some(ClientError::ApiError { body, .. })
            if matches!(body.code, ApiErrorCode::InvalidMetabolicNodeName) =>
        {
            Some(CliError::new(
                ErrorKind::Usage,
                format!("Can't name a node '{name}': {}", body.message),
            ))
        }
        _ => None,
    };
    refusal.map_or(error, anyhow::Error::from)
}

/// The error for a token that was issued, but whose install script couldn't be saved, which
/// nothing can read again once it is no longer on screen.
fn secret_lost(
    issued: &IssuedMetabolicNodeEnrollmentTokenResponse,
    error: &io::Error,
    shown: bool,
    context: &CliContext,
) -> CliError {
    let again = context.command(&["metabolic", "nodes", "add", &issued.node_name]);
    let advice = match shown {
        true => format!(
            "The install script was printed above and can't be shown again. Save it, or run \
             `{again}` for a new one. The token stops working at {}.",
            when(&issued.expires_at)
        ),
        false => format!(
            "The install script can't be shown again. Run `{again}` for a new one. The token \
             stops working at {}.",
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
    use crate::test_support::{api_error, context, failure};
    use crate::workspace::ProjectSource;

    const INSTALLER: &str = "https://console.example/api/v1/metabolic-node/install.sh";

    fn issued(name: &str) -> IssuedMetabolicNodeEnrollmentTokenResponse {
        IssuedMetabolicNodeEnrollmentTokenResponse {
            id: "token-1".into(),
            node_name: name.into(),
            expires_at: "2026-12-16T14:32:00.000Z".into(),
            secret: EnrollmentTokenSecret::new("k3x9Qm2v7B4n8C1z6W5x0R3t9Y2u7I4o1"),
        }
    }

    fn acme_chat() -> Project {
        Project {
            namespace: "acme".into(),
            name: "chat".into(),
            source: ProjectSource::Flag,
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

    #[test]
    fn given_a_token_when_writing_the_install_script_then_it_exports_the_token_and_runs_the_installer()
     {
        let script = install_script(INSTALLER, "k3x9Qm2v7B4n8C1z6W5x0R3t9Y2u7I4o1");

        assert_eq!(
            script.lines().skip(2).collect::<Vec<_>>(),
            [
                "METABOLIC_NODE_ENROLLMENT_TOKEN=k3x9Qm2v7B4n8C1z6W5x0R3t9Y2u7I4o1",
                "export METABOLIC_NODE_ENROLLMENT_TOKEN",
                "curl -fsSL https://console.example/api/v1/metabolic-node/install.sh | sh",
            ]
        );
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
        let up_to_the_installer = script.rsplit_once('\n').unwrap().0;
        let printing = format!("{up_to_the_installer}\nprintf %s \"${TOKEN_VARIABLE}\"");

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

    #[test]
    fn given_a_node_that_exists_when_the_console_refuses_its_name_then_it_conflicts_and_the_hint_lists_the_nodes()
     {
        let refusal = anyhow::Error::new(api_error(409, ApiErrorCode::MetabolicNodeNameTaken));

        let error = explain_refusal(refusal, "gpu-1", &acme_chat(), &context(&[]));

        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::Conflict);
        assert!(report.message.contains("gpu-1"), "{}", report.message);
        assert!(report.hint.unwrap().contains("nodes list"));
    }

    #[test]
    fn given_a_name_the_console_does_not_take_when_it_refuses_it_then_it_is_a_usage_error() {
        let refusal = anyhow::Error::new(api_error(400, ApiErrorCode::InvalidMetabolicNodeName));

        let error = explain_refusal(refusal, "gpu 1", &acme_chat(), &context(&[]));

        assert_eq!(classify(&error), ErrorKind::Usage);
    }

    #[test]
    fn given_another_refusal_when_adding_a_node_then_it_is_left_as_it_is() {
        let refusal = anyhow::Error::new(api_error(403, ApiErrorCode::LimitReached));

        let error = explain_refusal(refusal, "gpu-1", &acme_chat(), &context(&[]));

        assert_eq!(classify(&error), ErrorKind::LimitReached);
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

    #[test]
    fn given_a_script_in_a_file_when_summing_up_then_it_names_the_node_and_the_file() {
        let summary = summary(&issued("gpu-1"), Some(Path::new("gpu-1.sh")));

        assert!(summary.starts_with("gpu-1 can enroll until "), "{summary}");
        assert!(
            summary.ends_with("Its install script is in gpu-1.sh."),
            "{summary}"
        );
    }
}
