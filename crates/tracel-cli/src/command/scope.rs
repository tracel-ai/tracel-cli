use crate::helpers::resolve_project;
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
}

impl Scope for Project {
    fn resolve(flag: Option<&TracelProject>) -> anyhow::Result<Self> {
        let TracelProject { namespace, name } = resolve_project(flag)?.project;
        Ok(Self { namespace, name })
    }

    fn project(&self) -> Option<String> {
        Some(format!("{}/{}", self.namespace, self.name))
    }
}
