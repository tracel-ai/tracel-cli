use clap::Args;

use super::{PackagedCodeVersion, Packaging, build_package};
use crate::command::{Command, Effect, ProjectSelection};
use crate::console::connect;
use crate::context::CliContext;
use crate::helpers::{require_cargo_workspace, validate_project_exists_on_server};
use crate::ui::{FlowResult, Layout, short_digest};

/// Upload a code version of the workspace
#[derive(Args, Debug)]
pub struct UploadCodeVersion {
    #[command(flatten)]
    pub packaging: Packaging,
}

impl Command for UploadCodeVersion {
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

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::commands::package::Mode;
    use crate::error::{ErrorKind, classify};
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
    fn given_a_project_without_a_login_when_packaging_then_it_needs_a_login() {
        let error = failure(&["package", "--mode", "source", "--project", "alice/demo"]);

        assert_eq!(classify(&error), ErrorKind::NotAuthenticated);
    }
}
