use std::fmt;

use super::{NoFlags, Scope, ScopeFlags};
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
    type Flags = NoFlags;

    fn resolve(global: &ScopeFlags<'_>, _: NoFlags) -> anyhow::Result<Self> {
        Ok(resolve_project(global.project)?.into())
    }

    fn project(&self) -> Option<String> {
        Some(self.to_string())
    }
}
