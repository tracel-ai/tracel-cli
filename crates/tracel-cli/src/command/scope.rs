use std::fmt;

use crate::helpers::{ProjectSource, ResolvedProject, resolve_project};
use crate::tools::tracel_config::TracelProject;

/// What `tracel` was told, with flags every command takes, about where a command works.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScopeFlags<'a> {
    /// The project `--project` names.
    pub project: Option<&'a TracelProject>,
}

/// Where a command works, found on this machine without asking the Tracel Console.
pub trait Scope: Sized + 'static {
    fn resolve(flags: &ScopeFlags<'_>) -> anyhow::Result<Self>;

    /// The project the command's header names.
    fn project(&self) -> Option<String>;
}

/// This machine: the folder the command runs in, and what it keeps there. The command
/// finds what it works on itself.
pub struct Local;

impl Scope for Local {
    fn resolve(_: &ScopeFlags<'_>) -> anyhow::Result<Self> {
        Ok(Self)
    }

    fn project(&self) -> Option<String> {
        None
    }
}

/// The user's login, and what it reaches on the Tracel Console whatever the project.
pub struct Account;

impl Scope for Account {
    fn resolve(_: &ScopeFlags<'_>) -> anyhow::Result<Self> {
        Ok(Self)
    }

    fn project(&self) -> Option<String> {
        None
    }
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
    fn resolve(flags: &ScopeFlags<'_>) -> anyhow::Result<Self> {
        let ResolvedProject { project, source } = resolve_project(flags.project)?;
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
