mod code_version;

use clap::{Args, ValueEnum};
use serde::Serialize;

use code_version::PackagedCodeVersion;
pub use code_version::build_package;

use crate::command::{Command, Effect, ProjectSelection};
use crate::console::connect;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::helpers::{require_cargo_workspace, validate_project_exists_on_server};
use crate::tools::target;
use crate::ui::{FlowResult, Layout, Terminal, short_digest};

/// Upload a code version of the workspace
#[derive(Args, Debug)]
pub struct Package {
    #[command(flatten)]
    pub packaging: Packaging,
}

/// How the workspace is packaged, as `package` and `run --remote` take it.
#[derive(Args, Clone, Debug)]
pub struct Packaging {
    /// Package a compiled binary or the source
    #[arg(long, value_enum)]
    pub mode: Option<Mode>,
    /// Build for this target triple; repeat for more
    #[arg(long = "target", value_name = "TRIPLE")]
    pub targets: Vec<String>,
    /// Binary to build, when there are several
    #[arg(long, value_name = "NAME")]
    pub bin: Option<String>,
    /// Install missing Rust targets without asking
    #[arg(long)]
    pub install_targets: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Binary,
    Source,
}

const MODE_NEEDED: &str = "Packaging needs a mode.";
const MODE_HINT: &str = "Pass --mode binary or --mode source.";

impl Packaging {
    /// Reject flags that can't work before doing anything: a missing `--mode` without
    /// prompts, an unknown `--target`, or `--target` with `--mode source`.
    pub fn check(&self, terminal: &Terminal) -> anyhow::Result<()> {
        if self.mode.is_none() && !terminal.is_interactive() {
            return Err(CliError::new(ErrorKind::Usage, MODE_NEEDED)
                .with_hint(MODE_HINT)
                .into());
        }
        if let Some(mode) = self.mode {
            check_targets_allowed(mode, &self.targets)?;
        }
        for triple in &self.targets {
            target::parse_target(triple)?;
        }
        Ok(())
    }
}

impl Command for Package {
    const NAME: &'static str = "package";
    const EFFECT: Effect = Effect::Write;
    type Scope = ProjectSelection;
    type Output = FlowResult<PackagedCodeVersion>;

    fn layout(&self) -> Layout {
        Layout::flow("Package a code version")
    }

    /// It checks its flags, then the workspace, then the project, whichever fails first
    /// being what the user hears of.
    fn run(
        self,
        selection: ProjectSelection,
        context: &CliContext,
    ) -> anyhow::Result<Self::Output> {
        self.packaging.check(context.terminal())?;
        let workspace = require_cargo_workspace()?;
        let project = selection.required()?;
        let client = connect(context)?;
        validate_project_exists_on_server(&project, &client, context)?;

        let version = build_package(context, &workspace, &self.packaging)?
            .publish(context, &client, &project)?;
        let summary = summary(&version);
        Ok(FlowResult::new(version, summary))
    }
}

/// Say whether the code version was uploaded or already was.
fn summary(version: &PackagedCodeVersion) -> String {
    let digest = short_digest(&version.digest);
    if version.uploaded {
        format!("Uploaded code version {digest}.")
    } else {
        format!("Code version {digest} is already uploaded.")
    }
}

fn check_targets_allowed(mode: Mode, targets: &[String]) -> Result<(), CliError> {
    if mode == Mode::Source && !targets.is_empty() {
        return Err(CliError::new(
            ErrorKind::Usage,
            "--target is only valid with --mode binary.",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::{ErrorReport, classify};
    use crate::test_support::failure;

    fn code_version(uploaded: bool) -> PackagedCodeVersion {
        PackagedCodeVersion {
            namespace: "alice".into(),
            project: "demo".into(),
            digest: "67c31f69845e9a1e0a2b".into(),
            version_id: "9f3b".into(),
            mode: Mode::Source,
            targets: Vec::new(),
            uploaded,
        }
    }

    #[rstest]
    #[case::uploaded(true, "Uploaded code version 67c31f69845e.")]
    #[case::already_there(false, "Code version 67c31f69845e is already uploaded.")]
    fn given_a_code_version_when_summarizing_it_then_it_says_whether_it_was_uploaded(
        #[case] uploaded: bool,
        #[case] summary_line: &str,
    ) {
        assert_eq!(summary(&code_version(uploaded)), summary_line);
    }

    #[test]
    fn given_no_mode_and_no_terminal_when_packaging_then_it_asks_for_a_mode() {
        let error = failure(&["package"]);

        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::Usage);
        assert_eq!(report.message, MODE_NEEDED);
        assert_eq!(report.hint, Some(MODE_HINT));
    }

    #[test]
    fn given_targets_with_the_source_mode_when_packaging_then_they_are_refused() {
        let error = failure(&[
            "package",
            "--mode",
            "source",
            "--target",
            "x86_64-unknown-linux-gnu",
        ]);

        assert_eq!(classify(&error), ErrorKind::Usage);
        assert_eq!(
            ErrorReport::new(&error).message,
            "--target is only valid with --mode binary."
        );
    }

    #[test]
    fn given_a_project_without_a_login_when_packaging_then_it_needs_a_login() {
        let error = failure(&["package", "--mode", "source", "--project", "alice/demo"]);

        assert_eq!(classify(&error), ErrorKind::NotAuthenticated);
    }
}
