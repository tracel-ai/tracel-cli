use clap::Args;

use super::{PackagedCodeVersion, Packaging, build_package};
use crate::command::{Command, Effect, ProjectSelection};
use crate::context::CliContext;
use crate::ui::{FlowResult, Layout, short_digest};
use crate::workspace::require_cargo_workspace;

/// Upload a code version of the workspace
///
/// A code version is named by a digest of the workspace's source: the SHA-256 of `path:sha256`
/// lines sorted by path, one per file a source package holds. Binary packages use the same
/// digest and upload only the binaries, so every package of the same source, in either mode and
/// for any target, belongs to one code version. Only the files the code version doesn't have
/// yet are uploaded, such as the binary for a new target.
///
/// It checks its flags, then the workspace and the project, before it logs in or builds
/// anything. Without `--mode`, a terminal asks for it and elsewhere it fails with `USAGE`, as
/// it does for `--target` with `--mode source`.
///
/// `--mode binary` builds a release binary for each `--target`, or for the host when there is
/// none and no question can be asked. Cargo's output shows only when a build fails. `--bin`
/// builds only that binary; without it every binary is built, and a choice between several is
/// asked, or fails with `USAGE` when no question can be asked. A target rustup hasn't installed
/// fails with `USAGE` unless `--install-targets` installs it. On Linux, a build for another
/// architecture links with `aarch64-linux-gnu-gcc` or `x86_64-linux-gnu-gcc`, unless your cargo
/// config or `CARGO_TARGET_<TRIPLE>_LINKER` sets a linker. A build for another OS uses
/// `cargo zigbuild`, or `cargo xwin` for Windows; without it, the command only warns, and the
/// build may fail to link.
///
/// `--mode source` uploads the workspace's files, to be built where the code runs. It leaves
/// out what `.gitignore`, `.ignore`, `.git/info/exclude` and git's global excludes file match,
/// with or without a git repository, and always `.git` and `target`. Hidden files are packaged
/// only in a git repository. Packaging no file fails with `USAGE`.
#[derive(Args, Debug)]
pub struct UploadCodeVersion {
    #[command(flatten)]
    pub packaging: Packaging,
}

impl Command for UploadCodeVersion {
    const NAME: &'static str = "package";
    const EFFECT: Effect = Effect::Write;
    const RETURNS: &'static str = "The `namespace` and `project`, the `digest`, `version_id`, `mode` and `targets` of the code version, and whether it was `uploaded`, which is false when the Tracel Console already had all its files.";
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
        let project = selection.required(context)?;
        let console = project.connect_existing(context)?;

        let version = build_package(context, &workspace, &self.packaging)?.publish(
            context,
            console.client(),
            console.project(),
        )?;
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
}
