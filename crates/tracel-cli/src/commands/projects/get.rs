use std::io;

use clap::Args;
use serde::Serialize;
use tracel_client::ClientError;
use tracel_client::console::project::request::Visibility;

use super::list::visibility_name;
use crate::command::{Command, Effect, Project};
use crate::console::{connect, missing_project};
use crate::context::CliContext;
use crate::ui::{Details, Human, Render};
use crate::workspace::ProjectSource;

/// Show the current project
#[derive(Args, Debug)]
pub struct GetProject;

#[derive(Serialize)]
pub struct ProjectInfo {
    pub namespace: String,
    pub name: String,
    pub description: String,
    pub created_by: String,
    pub visibility: Visibility,
    pub source: ProjectSource,
}

impl Command for GetProject {
    const NAME: &'static str = "get";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = "The project's `namespace`, `name`, `description`, `created_by` and `visibility`, and the `source` that selected it (`flag`, `env` or `tracel.toml`).";
    type Scope = Project;
    type Output = ProjectInfo;

    fn run(self, selected: Project, context: &CliContext) -> anyhow::Result<ProjectInfo> {
        let client = connect(context)?;

        let project = client
            .get_project(&selected.namespace, &selected.name)
            .map_err(|e| unreadable_project(e, &selected, context))?;

        Ok(ProjectInfo {
            namespace: project.namespace_name,
            name: project.project_name,
            description: project.description,
            created_by: project.created_by,
            visibility: project.visibility,
            source: selected.source,
        })
    }
}

/// Say why `selected` can't be read: the Tracel Console has none by that name, or it failed.
fn unreadable_project(
    error: ClientError,
    selected: &Project,
    context: &CliContext,
) -> anyhow::Error {
    if error.is_not_found() {
        missing_project(selected, context).into()
    } else {
        anyhow::Error::new(error).context(format!("Can't read project {selected}"))
    }
}

impl Render for ProjectInfo {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Details::new()
            .field("Description", &self.description)
            .field("Visibility", visibility_name(&self.visibility))
            .field("Created by", &self.created_by)
            .field("Selected by", &self.source)
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(format!("Commands use {}/{}.", self.namespace, self.name))
    }
}
