use std::io;

use clap::Args;
use serde::Serialize;
use tracel_client::console::Client;
use tracel_client::console::project::request::Visibility;
use tracel_client::console::project::response::ProjectResponse;

use super::create::CreateProject;
use crate::command::{Account, Command, Effect};
use crate::console::connect;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::{Human, Listed, Paging, Render, Table, when};

/// List your and your organizations' projects
#[derive(Args, Debug)]
pub struct ListProjects {
    /// List only this namespace's projects
    #[arg(
        value_name = "NAMESPACE",
        value_parser = clap::builder::NonEmptyStringValueParser::new()
    )]
    pub owner: Option<String>,
    #[command(flatten)]
    pub paging: Paging,
}

#[derive(Serialize)]
#[serde(transparent)]
pub struct Projects {
    /// In the order the Tracel Console gives them: the user's, then each organization's.
    pub projects: Listed<ProjectResponse>,
    /// The command that creates a project, for a list that has none.
    #[serde(skip)]
    pub create: String,
}

impl Projects {
    fn listed(projects: Listed<ProjectResponse>, context: &CliContext) -> Self {
        Self {
            projects,
            create: context.console_command::<CreateProject>(&["NAMESPACE/NAME"]),
        }
    }
}

impl Command for ListProjects {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str =
        "The projects, as the Tracel Console describes them, in `items` with their `total`.";
    type Scope = Account;
    type Output = Projects;

    fn run(self, _: Account, context: &CliContext) -> anyhow::Result<Projects> {
        let client = connect(context)?;
        let projects = match self.owner.as_deref() {
            None => all_projects(&client),
            Some(namespace) if namespace == client.user().namespace => user_projects(&client),
            Some(namespace) => organization_projects(&client, namespace),
        };
        Ok(Projects::listed(self.paging.cut(projects?), context))
    }
}

fn user_projects(client: &Client) -> anyhow::Result<Vec<ProjectResponse>> {
    Ok(client.list_user_projects(&client.user().namespace)?)
}

/// The projects of the user, then of each of their organizations.
fn all_projects(client: &Client) -> anyhow::Result<Vec<ProjectResponse>> {
    let mut projects = user_projects(client)?;
    for organization in client.get_user_organizations()?.organizations {
        projects.extend(client.list_organization_projects(&organization.namespace)?);
    }
    Ok(projects)
}

/// The projects of the organization `namespace`, which the user must belong to.
fn organization_projects(client: &Client, namespace: &str) -> anyhow::Result<Vec<ProjectResponse>> {
    let organizations: Vec<String> = client
        .get_user_organizations()?
        .organizations
        .into_iter()
        .map(|organization| organization.namespace)
        .collect();
    if !organizations.iter().any(|name| name == namespace) {
        return Err(unknown_namespace(namespace, &client.user().namespace, &organizations).into());
    }
    Ok(client.list_organization_projects(namespace)?)
}

/// Build the error for a `namespace` that is neither the user's nor an organization's.
fn unknown_namespace(namespace: &str, user: &str, organizations: &[String]) -> CliError {
    let available = std::iter::once(user)
        .chain(organizations.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(", ");
    CliError::new(
        ErrorKind::NotFound,
        format!("Unknown namespace '{namespace}'. Namespaces: {available}."),
    )
}

impl Render for Projects {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["PROJECT", "VISIBILITY", "DESCRIPTION", "CREATED AT"])
            .shrink("DESCRIPTION")
            .rows(self.projects.items.iter().map(|project| {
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
        Some(self.projects.tally(
            ["project", "projects"],
            &format!("No projects yet. Create one with `{}`.", self.create),
        ))
    }
}

pub fn visibility_name(visibility: &Visibility) -> &'static str {
    match visibility {
        Visibility::Private => "private",
        Visibility::Public => "public",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{context, suggested};

    #[test]
    fn given_no_project_when_summing_up_the_list_then_it_says_how_to_create_one_on_the_same_console()
     {
        let listed = Projects::listed(Vec::new().into(), &context(&["-C", "training", "--dev"]));

        let summary = listed.summary().unwrap();

        assert_eq!(
            summary,
            "No projects yet. Create one with `tracel projects create NAMESPACE/NAME --dev`."
        );
        suggested(&summary);
    }
}
