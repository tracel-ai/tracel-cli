//! Loading the Cargo workspace around the current directory, and the project it is linked
//! to, with errors that say what to do next.

use std::path::PathBuf;

use super::cargo::locate_manifest;
use super::project_context::{ErrorKind, ProjectContext, ProjectContextError};
use super::workspace_info::WorkspaceInfo;
use crate::error::{CliError, ErrorKind as CliErrorKind};

fn find_manifest() -> anyhow::Result<PathBuf> {
    locate_manifest().ok_or_else(|| {
        CliError::new(CliErrorKind::Usage, "Not in a Cargo workspace.")
            .with_hint("Run it in your project's directory, or pass -C <DIR>.")
            .into()
    })
}

/// Turn a workspace error into one that says what to do next.
fn explain_project_context_error(e: ProjectContextError) -> anyhow::Error {
    let (kind, hint) = match e.kind() {
        ErrorKind::ManifestNotFound => (
            CliErrorKind::Usage,
            Some("Run it in your project's directory, or pass -C <DIR>."),
        ),
        ErrorKind::Parsing => (CliErrorKind::Usage, None),
        ErrorKind::ProjectInitialization | ErrorKind::Unexpected => return e.into(),
    };

    let mut message = e.to_string();
    let mut cause = std::error::Error::source(&e);
    while let Some(err) = cause {
        message.push_str(&format!(": {err}"));
        cause = err.source();
    }

    let error = CliError::new(kind, message);
    match hint {
        Some(hint) => error.with_hint(hint).into(),
        None => error.into(),
    }
}

/// Load the workspace and the project it is linked to, `None` when it isn't linked.
pub fn linked_project() -> anyhow::Result<Option<ProjectContext>> {
    let manifest_path = find_manifest()?;
    ProjectContext::load(&manifest_path).map_err(explain_project_context_error)
}

/// Load the Cargo workspace around the current directory, linked or not.
pub fn require_cargo_workspace() -> anyhow::Result<WorkspaceInfo> {
    let manifest_path = find_manifest()?;
    WorkspaceInfo::load_from_path(&manifest_path).map_err(explain_project_context_error)
}

/// The linked workspace `tracel init` ends on rather than link. `None` when it links: with
/// `force`, or when no link can be read. Fails outside a workspace.
pub fn linked_project_to_keep(force: bool) -> anyhow::Result<Option<ProjectContext>> {
    let manifest_path = find_manifest()?;
    let linked = ProjectContext::load(&manifest_path).ok().flatten();
    Ok(linked.filter(|_| !force))
}
