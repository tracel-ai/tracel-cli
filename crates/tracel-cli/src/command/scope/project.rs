use std::fmt;

use super::{NoFlags, Scope, ScopeFlags, ScopeKind};
use crate::error::{CliError, ErrorKind};
use crate::workspace::{ProjectSource, ResolvedProject, resolve_project};

/// The project `--project`, the environment or `tracel.toml` names.
pub struct Project {
    pub namespace: String,
    pub name: String,
    pub source: ProjectSource,
}

impl fmt::Display for Project {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.namespace, self.name)
    }
}

impl From<ResolvedProject> for Project {
    fn from(resolved: ResolvedProject) -> Self {
        Self {
            namespace: resolved.project.namespace,
            name: resolved.project.name,
            source: resolved.source,
        }
    }
}

impl Scope for Project {
    const KIND: ScopeKind = ScopeKind::Project;

    type Flags = NoFlags;

    fn resolve(global: &ScopeFlags<'_>, _: NoFlags) -> anyhow::Result<Self> {
        let project = resolve_project(global.project)?;
        Ok(project
            .ok_or_else(|| Self::none_selected(global.link))?
            .into())
    }

    fn project(&self) -> Option<String> {
        Some(self.to_string())
    }
}

impl Project {
    /// The error for a folder where nothing selects a project, with `link`, the command that
    /// links it to one.
    pub fn none_selected(link: &str) -> CliError {
        CliError::new(ErrorKind::NotFound, "No project here.").with_hint(format!(
            "Run `{link}`, or pass --project <namespace>/<name>."
        ))
    }
}
