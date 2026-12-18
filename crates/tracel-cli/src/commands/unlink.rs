use clap::Args;
use serde::Serialize;

use super::link::LinkWorkspace;
use crate::command::{Command, Effect, Local};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::{FlowResult, Layout};
use crate::workspace::{ProjectContext, linked_project};

/// Unlink the workspace from its project
///
/// Removes `tracel.toml` without asking, since `link` puts it back, and fails with `NOT_FOUND`
/// when the workspace isn't linked.
#[derive(Args, Debug)]
pub struct UnlinkWorkspace;

/// The project that was unlinked.
#[derive(Serialize)]
pub struct Unlinked {
    pub unlinked: bool,
    pub namespace: String,
    pub name: String,
}

impl Command for UnlinkWorkspace {
    const NAME: &'static str = "unlink";
    const EFFECT: Effect = Effect::Write;
    const RETURNS: &'static str =
        "Whether it `unlinked`, and the `namespace` and `name` of the project it was linked to.";
    type Scope = Local;
    type Output = FlowResult<Unlinked>;

    fn layout(&self) -> Layout {
        Layout::flow("Unlink this workspace from its project")
    }

    fn run(self, _: Local, context: &CliContext) -> anyhow::Result<Self::Output> {
        let workspace = linked_project()?.ok_or_else(|| not_linked(context))?;
        unlink(workspace)
    }
}

/// Remove the link of `workspace`, which `link` puts back.
fn unlink(workspace: ProjectContext) -> anyhow::Result<FlowResult<Unlinked>> {
    let linked = workspace.get_project();
    let name = linked.to_string();
    ProjectContext::unlink(&workspace.get_manifest_path())?;

    let unlinked = Unlinked {
        unlinked: true,
        namespace: linked.namespace.clone(),
        name: linked.name.clone(),
    };
    Ok(FlowResult::new(unlinked, format!("Unlinked {name}.")))
}

/// The error for a workspace that has no link to remove.
fn not_linked(context: &CliContext) -> CliError {
    let link = context.workspace_command::<LinkWorkspace>(&[]);
    CliError::new(
        ErrorKind::NotFound,
        "This workspace isn't linked to a project.",
    )
    .with_hint(format!("Run `{link}` to link it."))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use tempfile::TempDir;

    use super::*;
    use crate::error::ErrorReport;
    use crate::test_support::{context, linked_workspace, stays_in_place, suggested};
    use crate::workspace::TracelProject;

    /// What unlinking the workspace linked to alice/demo did.
    struct Attempt {
        _folder: TempDir,
        link: PathBuf,
        result: anyhow::Result<FlowResult<Unlinked>>,
    }

    fn unlink_alice_demo() -> Attempt {
        let (folder, workspace) = linked_workspace("alice/demo");
        let link = TracelProject::path(&workspace.workspace_info.workspace_root);
        let _stays = stays_in_place();
        let result = unlink(workspace);
        Attempt {
            _folder: folder,
            link,
            result,
        }
    }

    #[test]
    fn given_no_terminal_when_unlinking_then_the_link_goes_without_a_question() {
        let attempt = unlink_alice_demo();

        assert!(!attempt.link.exists());
    }

    #[test]
    fn given_a_linked_workspace_when_unlinking_then_the_summary_names_the_project() {
        let result = unlink_alice_demo().result.unwrap();

        assert_eq!(result.summary, "Unlinked alice/demo.");
    }

    #[test]
    fn given_no_link_to_remove_when_unlinking_then_the_hint_links_on_the_same_console() {
        let error = anyhow::Error::new(not_linked(&context(&["--dev"])));

        let hint = ErrorReport::new(&error).hint.unwrap();
        assert_eq!(hint, "Run `tracel link --dev` to link it.");
        suggested(hint);
    }
}
