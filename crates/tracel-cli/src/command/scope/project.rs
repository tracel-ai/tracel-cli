use std::fmt;

use super::{NoFlags, Scope, ScopeFlags};
use crate::helpers::{ProjectSource, ResolvedProject, resolve_project};

/// The project `--project`, the environment or `tracel.toml` names.
#[derive(Clone)]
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

impl Scope for Project {
    type Flags = NoFlags;

    fn resolve(global: &ScopeFlags<'_>, _: NoFlags) -> anyhow::Result<Self> {
        let ResolvedProject { project, source } = resolve_project(global.project)?;
        Ok(Self {
            namespace: project.namespace,
            name: project.name,
            source,
        })
    }

    fn project(&self) -> Option<String> {
        Some(self.to_string())
    }
}
