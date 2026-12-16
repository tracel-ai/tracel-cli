use clap::Args;
use serde::Serialize;

use super::link::LinkWorkspace;
use crate::command::{Command, Confirmation, Effect, Local, Question};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::{FlowResult, Layout, Terminal};
use crate::workspace::{ProjectContext, linked_project};

/// Unlink the workspace from its project
#[derive(Args, Debug)]
#[command(mut_arg("yes", |yes| yes.help("Unlink without asking")))]
pub struct UnlinkWorkspace {
    #[command(flatten)]
    pub confirmation: Confirmation,
}

/// The project that was unlinked.
#[derive(Serialize)]
pub struct Unlinked {
    pub unlinked: bool,
    pub namespace: String,
    pub name: String,
}

impl Command for UnlinkWorkspace {
    const NAME: &'static str = "unlink";
    const EFFECT: Effect = Effect::Destroy;
    type Scope = Local;
    type Output = FlowResult<Unlinked>;

    fn layout(&self) -> Layout {
        Layout::flow("Unlink this workspace from its project")
    }

    fn run(self, _: Local, context: &CliContext) -> anyhow::Result<Self::Output> {
        let workspace = linked_project()?.ok_or_else(|| not_linked(context))?;
        self.unlink(workspace, context.terminal())
    }
}

impl UnlinkWorkspace {
    /// Remove the link of `workspace` once the user agrees.
    fn unlink(
        self,
        workspace: ProjectContext,
        terminal: &Terminal,
    ) -> anyhow::Result<FlowResult<Unlinked>> {
        let linked = workspace.get_project();
        let name = linked.to_string();
        self.confirmation.ask(terminal, question(&name))?;

        ProjectContext::unlink(&workspace.get_manifest_path())?;

        let unlinked = Unlinked {
            unlinked: true,
            namespace: linked.namespace.clone(),
            name: linked.name.clone(),
        };
        Ok(FlowResult::new(unlinked, format!("Unlinked {name}.")))
    }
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

fn question(name: &str) -> Question {
    Question {
        text: format!("Unlink {name}?"),
        action: format!("Unlinking {name}"),
        verb: "unlink",
        declined: "Nothing was unlinked.".into(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use tempfile::TempDir;

    use super::*;
    use crate::error::{ErrorKind, ErrorReport, classify};
    use crate::test_support::{arguments, context, linked_workspace, stays_in_place, suggested};
    use crate::workspace::TracelProject;

    /// What unlinking the workspace linked to alice/demo did, with no terminal to ask on.
    struct Attempt {
        _folder: TempDir,
        link: PathBuf,
        result: anyhow::Result<FlowResult<Unlinked>>,
    }

    fn unlink_alice_demo(args: &[&str]) -> Attempt {
        let (folder, workspace) = linked_workspace("alice/demo");
        let link = TracelProject::path(&workspace.workspace_info.workspace_root);
        let context = context(&[]);
        let _stays = stays_in_place();
        let result = arguments::<UnlinkWorkspace>(args).unlink(workspace, context.terminal());
        Attempt {
            _folder: folder,
            link,
            result,
        }
    }

    #[test]
    fn given_no_terminal_and_no_yes_when_unlinking_then_it_needs_yes() {
        let error = unlink_alice_demo(&[]).result.err().unwrap();

        assert_eq!(classify(&error), ErrorKind::ConfirmationRequired);
        assert!(ErrorReport::new(&error).hint.unwrap().contains("--yes"));
    }

    #[test]
    fn given_no_terminal_and_no_yes_when_unlinking_then_the_link_stays() {
        let attempt = unlink_alice_demo(&[]);

        assert!(attempt.link.exists());
    }

    #[test]
    fn given_yes_when_unlinking_then_the_link_goes() {
        let attempt = unlink_alice_demo(&["--yes"]);

        assert!(!attempt.link.exists());
    }

    #[test]
    fn given_yes_when_unlinking_then_the_summary_names_the_project() {
        let result = unlink_alice_demo(&["--yes"]).result.unwrap();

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
