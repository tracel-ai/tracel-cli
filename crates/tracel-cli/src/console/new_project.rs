//! Creating a project on the Tracel Console: who can own it, and what it can be called.

use anyhow::Context;
use tracel_client::console::Client;
use tracel_client::console::project::request::Visibility;
use tracel_client::console::project::response::ProjectResponse;

use crate::error::{CliError, ErrorKind};

/// A namespace that can own a project: the user's own or one of their organizations'.
#[derive(Clone, PartialEq, Eq)]
pub enum Owner {
    User(String),
    Organization(String),
}

impl Owner {
    pub fn name(&self) -> &str {
        match self {
            Self::User(name) | Self::Organization(name) => name,
        }
    }

    /// The path of the web Console page of the project `name` that it owns.
    pub fn project_path(&self, name: &str) -> String {
        match self {
            Self::User(namespace) => format!("/users/{namespace}/projects/{name}"),
            Self::Organization(namespace) => format!("/orgs/{namespace}/projects/{name}"),
        }
    }

    /// Find the owner `namespace` names among those the user of `client` can create a
    /// project for: themselves, and their organizations.
    pub fn named(client: &Client, namespace: &str) -> anyhow::Result<Self> {
        let user_namespace = &client.user().namespace;
        if namespace == user_namespace {
            return Ok(Self::User(user_namespace.clone()));
        }
        let organizations = client.get_user_organizations()?.organizations;
        organizations
            .iter()
            .find(|organization| organization.namespace == namespace)
            .map(|organization| Self::Organization(organization.namespace.clone()))
            .ok_or_else(|| {
                let names: Vec<&str> = std::iter::once(user_namespace.as_str())
                    .chain(organizations.iter().map(|o| o.namespace.as_str()))
                    .collect();
                unknown_owner(namespace, &names).into()
            })
    }

    /// Create the private project `name` that it owns.
    pub fn create_project(
        &self,
        client: &Client,
        name: &str,
        description: Option<&str>,
    ) -> anyhow::Result<ProjectResponse> {
        let created = match self {
            Self::User(_) => client.create_user_project(name, description, Visibility::Private),
            Self::Organization(organization) => client.create_organization_project(
                organization,
                name,
                description,
                Visibility::Private,
            ),
        };
        created.with_context(|| format!("Can't create project {}/{name}", self.name()))
    }
}

/// Build the error for an owner that is not one of `owners`, the namespaces that can be.
fn unknown_owner(owner: &str, owners: &[&str]) -> CliError {
    CliError::new(
        ErrorKind::Usage,
        format!("Unknown owner '{owner}'. Owners: {}.", owners.join(", ")),
    )
}

/// Check that `name` is one the Tracel Console takes for a project.
pub fn validate_project_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("A project name can't be empty.".to_string());
    }
    if !name
        .chars()
        .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
    {
        return Err("Project names use only letters, digits, '_' and '-'.".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::user(Owner::User("alice".into()), "/users/alice/projects/demo")]
    #[case::organization(Owner::Organization("acme".into()), "/orgs/acme/projects/demo")]
    fn given_an_owner_when_linking_to_its_project_then_the_path_is_the_one_of_its_kind(
        #[case] owner: Owner,
        #[case] path: &str,
    ) {
        assert_eq!(owner.project_path("demo"), path);
    }

    #[rstest]
    #[case::letters_and_digits("Project123")]
    #[case::underscore_and_hyphen("my_project-1")]
    #[case::accented_letter("modèle")]
    fn given_letters_digits_underscores_or_hyphens_when_validating_a_project_name_then_it_is_valid(
        #[case] name: &str,
    ) {
        let validated = validate_project_name(name);

        assert_eq!(validated, Ok(()));
    }

    #[rstest]
    #[case::empty("")]
    #[case::space("my project")]
    #[case::dot("project.name")]
    #[case::slash("project/name")]
    fn given_another_character_when_validating_a_project_name_then_it_is_invalid(
        #[case] name: &str,
    ) {
        let validated = validate_project_name(name);

        assert!(validated.is_err());
    }
}
