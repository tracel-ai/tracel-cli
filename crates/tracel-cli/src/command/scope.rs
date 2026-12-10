use std::fmt;

use crate::helpers::{ProjectSource, ResolvedProject, resolve_project};
use crate::tools::tracel_config::TracelProject;

/// Where a command works, found on this machine without asking the Tracel Console.
pub trait Scope: Sized + 'static {
    /// Find it, given the project `--project` names.
    fn resolve(flag: Option<&TracelProject>) -> anyhow::Result<Self>;

    /// The project the command's header names.
    fn project(&self) -> Option<String>;
}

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

impl Scope for Project {
    fn resolve(flag: Option<&TracelProject>) -> anyhow::Result<Self> {
        let ResolvedProject { project, source } = resolve_project(flag)?;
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
