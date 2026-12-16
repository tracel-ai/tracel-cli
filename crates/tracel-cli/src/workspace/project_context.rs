use std::path::{Path, PathBuf};

use super::{TracelProject, WorkspaceInfo};

/// What went wrong with a workspace or its link.
#[derive(Debug)]
pub enum ErrorKind {
    ManifestNotFound,
    Parsing,
    Linking,
    Unexpected,
}

/// An error about a workspace or its link.
#[derive(thiserror::Error, Debug)]
pub struct ProjectContextError {
    message: String,
    kind: ErrorKind,
    #[source]
    source: Option<anyhow::Error>,
}

impl ProjectContextError {
    pub fn new(message: String, kind: ErrorKind, source: Option<anyhow::Error>) -> Self {
        Self {
            message,
            kind,
            source,
        }
    }

    pub fn kind(&self) -> &ErrorKind {
        &self.kind
    }
}

impl std::fmt::Display for ProjectContextError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

/// A workspace and the project it is linked to.
pub struct ProjectContext {
    pub workspace_info: WorkspaceInfo,
    pub project: TracelProject,
}

impl ProjectContext {
    /// Load the workspace of `manifest_path` and the project it is linked to, `None` when it
    /// isn't linked.
    pub fn load(manifest_path: &Path) -> Result<Option<Self>, ProjectContextError> {
        let workspace_info = WorkspaceInfo::load_from_path(manifest_path)?;

        let project = TracelProject::load(&workspace_info.workspace_root).map_err(|e| {
            ProjectContextError::new(
                "Can't read tracel.toml".to_string(),
                ErrorKind::Parsing,
                Some(e.into()),
            )
        })?;

        Ok(project.map(|project| Self {
            workspace_info,
            project,
        }))
    }

    /// Link the workspace of `manifest_path` to `project`, writing its `tracel.toml`.
    pub fn link(project: TracelProject, manifest_path: &Path) -> Result<Self, ProjectContextError> {
        let workspace_info = WorkspaceInfo::load_from_path(manifest_path)?;

        project.save(&workspace_info.workspace_root).map_err(|e| {
            ProjectContextError::new(
                "Can't write tracel.toml".to_string(),
                ErrorKind::Linking,
                Some(e.into()),
            )
        })?;

        Ok(Self {
            workspace_info,
            project,
        })
    }

    pub fn unlink(manifest_path: &Path) -> Result<(), ProjectContextError> {
        let workspace_info = WorkspaceInfo::load_from_path(manifest_path)?;

        TracelProject::remove(&workspace_info.workspace_root).map_err(|e| {
            ProjectContextError::new(
                "Can't remove tracel.toml".to_string(),
                ErrorKind::Unexpected,
                Some(e.into()),
            )
        })?;

        Ok(())
    }

    pub fn get_project(&self) -> &TracelProject {
        &self.project
    }

    pub fn get_manifest_path(&self) -> PathBuf {
        self.workspace_info.get_manifest_path()
    }
}
