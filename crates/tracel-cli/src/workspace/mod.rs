//! The Cargo workspace a command works in, the `tracel.toml` that links it to a project of
//! the Tracel Console, and which project a command is about.

mod binary;
mod cargo;
mod current_workspace;
mod project_context;
#[cfg(test)]
mod project_to_keep;
mod selected_project;
mod tracel_toml;
mod workspace_info;

pub use binary::{Binary, binaries, find_binary};
pub use cargo::cargo_command;
pub use current_workspace::{linked_project, linked_project_to_keep, require_cargo_workspace};
pub use project_context::ProjectContext;
pub use selected_project::{
    ProjectSource, ResolvedProject, parse_project, parse_project_argument, resolve_project,
};
pub use tracel_toml::TracelProject;
pub use workspace_info::WorkspaceInfo;
