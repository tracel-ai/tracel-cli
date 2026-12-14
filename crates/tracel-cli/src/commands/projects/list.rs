use std::io;

use clap::Args;
use serde::Serialize;
use tracel_client::console::project::request::Visibility;
use tracel_client::console::project::response::ProjectResponse;

use crate::command::{Account, Command, Effect};
use crate::console::connect;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::{Human, Render, Table, list_summary, when};

/// List your and your organizations' projects
#[derive(Args, Debug)]
pub struct ListProjects {
    /// List only this namespace's projects
    #[arg(value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub namespace: Option<String>,
}

#[derive(Serialize)]
#[serde(transparent)]
pub struct Projects(pub Vec<ProjectResponse>);

impl Command for ListProjects {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    type Scope = Account;
    type Output = Projects;

    fn run(self, _: Account, context: &CliContext) -> anyhow::Result<Projects> {
        let client = connect(context)?;
        let user_namespace = &client.user().namespace;
        let mut projects = Vec::new();
        if self
            .namespace
            .as_deref()
            .is_none_or(|namespace| namespace == user_namespace)
        {
            projects.extend(client.list_user_projects(user_namespace)?);
            if self.namespace.is_some() {
                return Ok(Projects(projects));
            }
        }
        let organizations = client.get_user_organizations()?;
        if let Some(namespace) = self.namespace {
            if !organizations
                .organizations
                .iter()
                .any(|organization| organization.namespace == namespace)
            {
                let available = std::iter::once(user_namespace.as_str())
                    .chain(
                        organizations
                            .organizations
                            .iter()
                            .map(|organization| organization.namespace.as_str()),
                    )
                    .collect::<Vec<_>>()
                    .join(", ");
                return Err(CliError::new(
                    ErrorKind::NotFound,
                    format!("Unknown namespace '{namespace}'. Namespaces: {available}."),
                )
                .into());
            }
            projects.extend(client.list_organization_projects(&namespace)?);
        } else {
            for organization in organizations.organizations {
                projects.extend(client.list_organization_projects(&organization.namespace)?);
            }
        }
        Ok(Projects(projects))
    }
}

impl Render for Projects {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["PROJECT", "VISIBILITY", "DESCRIPTION", "CREATED AT"])
            .shrink("DESCRIPTION")
            .rows(self.0.iter().map(|project| {
                [
                    format!("{}/{}", project.namespace_name, project.project_name),
                    visibility_name(&project.visibility).into(),
                    project.description.clone(),
                    when(&project.created_at),
                ]
            }))
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(list_summary(
            self.0.len(),
            self.0.len() as u64,
            ["project", "projects"],
            "No projects yet. Create one with `tracel init`.",
        ))
    }
}

pub fn visibility_name(visibility: &Visibility) -> &'static str {
    match visibility {
        Visibility::Private => "private",
        Visibility::Public => "public",
    }
}
