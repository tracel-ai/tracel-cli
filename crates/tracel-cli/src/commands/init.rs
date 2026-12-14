use anyhow::Context;
use clap::Args;
use serde::Serialize;
use tracel_client::console::Client;
use tracel_client::console::project::response::ProjectResponse;
use tracel_client::console::user::response::UserResponseSchema;

use crate::command::{Command, Confirmation, Effect, Local, Question};
use crate::console::{Owner, connect, validate_project_name};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::helpers::{can_initialize_project, require_cargo_workspace, require_linked_project};
use crate::tools::project_context::ProjectContext;
use crate::tools::tracel_config::TracelProject;
use crate::ui::{FlowResult, Layout, Terminal, Unanswered};

/// Link the workspace to a Tracel Console project
#[derive(Args, Debug)]
#[command(mut_arg("yes", |yes| yes.help("Link an existing project without asking")))]
pub struct LinkWorkspace {
    /// Relink a workspace that is already linked
    #[arg(long, short = 'f')]
    pub force: bool,
    /// Own the project as yourself or an organization
    #[arg(long, value_name = "NAMESPACE")]
    pub owner: Option<String>,
    /// Use this project name
    #[arg(long, value_name = "PROJECT")]
    pub name: Option<String>,
    /// Describe a new project
    #[arg(long, value_name = "TEXT")]
    pub description: Option<String>,
    #[command(flatten)]
    pub confirmation: Confirmation,
}

/// The project the workspace is linked to. `url` is null when it already was.
#[derive(Serialize)]
pub struct ProjectLinked {
    pub namespace: String,
    pub name: String,
    pub created: bool,
    pub url: Option<String>,
}

impl Command for LinkWorkspace {
    const NAME: &'static str = "init";
    const EFFECT: Effect = Effect::Write;
    type Scope = Local;
    type Output = FlowResult<ProjectLinked>;

    fn layout(&self) -> Layout {
        Layout::flow("Link this workspace to a Tracel Console project")
    }

    fn run(self, _: Local, context: &CliContext) -> anyhow::Result<Self::Output> {
        if let Some(name) = &self.name {
            validate_project_name(name)
                .map_err(|message| CliError::new(ErrorKind::Usage, message))?;
        }
        if !can_initialize_project(self.force)? {
            return self.already_linked(require_linked_project()?, context);
        }
        let client = connect(context)?;
        self.link(context, &client)
    }
}

impl LinkWorkspace {
    /// End on the project `workspace` is linked to, unless the flags ask for another.
    fn already_linked(
        &self,
        workspace: ProjectContext,
        context: &CliContext,
    ) -> anyhow::Result<FlowResult<ProjectLinked>> {
        let linked = workspace.get_project();
        let other_namespace = self
            .owner
            .as_deref()
            .is_some_and(|owner| owner != linked.namespace);
        let other_name = self.name.as_deref().is_some_and(|name| name != linked.name);
        if other_namespace || other_name {
            return Err(CliError::new(
                ErrorKind::Conflict,
                format!("This workspace is already linked to {linked}."),
            )
            .with_hint("Pass --force to link another project.")
            .into());
        }
        context
            .terminal()
            .info("Pass --force to link another project.");
        let already = ProjectLinked {
            namespace: linked.namespace.clone(),
            name: linked.name.clone(),
            created: false,
            url: None,
        };
        Ok(FlowResult::new(
            already,
            format!("Already linked to {linked}."),
        ))
    }

    /// Link the workspace to the project the flags or prompts choose, creating it when the
    /// Tracel Console has none by that name.
    fn link(
        self,
        context: &CliContext,
        client: &Client,
    ) -> anyhow::Result<FlowResult<ProjectLinked>> {
        let user = client.get_current_user()?;
        let workspace_info = require_cargo_workspace()?;
        let terminal = context.terminal();

        let owner = choose_owner(&user, self.owner.as_deref(), client, terminal)?;
        let name = match self.name {
            Some(name) => name,
            None => prompt_project_name(&workspace_info.workspace_name, terminal)?,
        };

        let (project, created) = match existing_project(client, &owner, &name)? {
            Some(project) => (
                confirm_existing_project(self.confirmation, &project, terminal)?,
                false,
            ),
            None => (
                create_project(client, &owner, &name, self.description, terminal)?,
                true,
            ),
        };

        ProjectContext::init(project.clone(), &workspace_info.get_manifest_path())?;

        let url = context.web_console().join(&owner.project_path(&name))?;
        let link = terminal.format_url(&url);
        let summary = if created {
            format!("Created and linked {project} at {link}.")
        } else {
            format!("Linked to {project} at {link}.")
        };

        let linked = ProjectLinked {
            namespace: project.namespace,
            name: project.name,
            created,
            url: Some(url.to_string()),
        };
        Ok(FlowResult::new(linked, summary).followed_by([context.command(&["run", "--list"])]))
    }
}

/// Choose the owner `--owner` names, else ask the user.
fn choose_owner(
    user: &UserResponseSchema,
    owner: Option<&str>,
    client: &Client,
    terminal: &Terminal,
) -> anyhow::Result<Owner> {
    if let Some(owner) = owner {
        return Owner::named(client, owner);
    }
    let organizations = client.get_user_organizations()?.organizations;
    let mut owners = vec![(
        Owner::User(user.namespace.clone()),
        format!("{} (you)", user.username),
        "",
    )];
    owners.extend(organizations.iter().map(|organization| {
        (
            Owner::Organization(organization.namespace.clone()),
            organization.name.clone(),
            "",
        )
    }));
    let names: Vec<&str> = owners.iter().map(|(owner, _, _)| owner.name()).collect();
    let unanswered = Unanswered::new(
        "Linking needs an owner.",
        format!("Pass --owner with {}.", names.join(" or ")),
    );
    terminal.select("Owner", &owners, None, unanswered)
}

/// Ask for a project name, `workspace_name` by default.
fn prompt_project_name(workspace_name: &str, terminal: &Terminal) -> anyhow::Result<String> {
    let input = terminal.input_validated(
        "Project name",
        workspace_name,
        Unanswered::new("Linking needs a project name.", "Pass --name <project>."),
        |input| {
            if input.is_empty() {
                return Ok(());
            }
            validate_project_name(input)
        },
    )?;
    let name = if input.is_empty() {
        workspace_name.to_string()
    } else {
        input
    };
    validate_project_name(&name).map_err(|message| CliError::new(ErrorKind::Usage, message))?;
    Ok(name)
}

/// The project `owner` has under `name`, if the Tracel Console has one.
fn existing_project(
    client: &Client,
    owner: &Owner,
    name: &str,
) -> anyhow::Result<Option<ProjectResponse>> {
    match client.get_project(owner.name(), name) {
        Ok(project) => Ok(Some(project)),
        Err(e) if e.is_not_found() => Ok(None),
        Err(e) => Err(e).with_context(|| format!("Can't look up {}/{name}", owner.name())),
    }
}

/// Link `project`, which already exists, once the user agrees or `--yes` says so.
fn confirm_existing_project(
    confirmation: Confirmation,
    project: &ProjectResponse,
    terminal: &Terminal,
) -> anyhow::Result<TracelProject> {
    let name = format!("{}/{}", project.namespace_name, project.project_name);
    let question = Question {
        text: format!("Link existing project {name}?"),
        action: format!("Linking {name}"),
        verb: "link it",
        declined: "Nothing was linked.".into(),
    };
    confirmation.ask(terminal, question)?;
    Ok(TracelProject {
        namespace: project.namespace_name.clone(),
        name: project.project_name.clone(),
    })
}

fn create_project(
    client: &Client,
    owner: &Owner,
    name: &str,
    description: Option<String>,
    terminal: &Terminal,
) -> anyhow::Result<TracelProject> {
    let description = match description {
        Some(description) => description,
        None if terminal.is_interactive() => terminal.input(
            "Description (optional)",
            Unanswered::new(
                format!("Creating {}/{name} needs a description.", owner.name()),
                "Pass --description <text>.",
            ),
        )?,
        None => String::new(),
    };
    let description = (!description.is_empty()).then_some(description);

    let project = owner.create_project(client, name, description.as_deref())?;
    Ok(TracelProject {
        namespace: project.namespace_name,
        name: project.project_name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{ErrorReport, classify};
    use crate::test_support::{arguments, context, linked_workspace, project_response};

    #[test]
    fn given_no_terminal_and_no_yes_when_linking_an_existing_project_then_it_needs_yes() {
        let context = context(&[]);
        let existing = project_response("alice", "demo");

        let error = confirm_existing_project(arguments(&[]), &existing, context.terminal())
            .err()
            .unwrap();

        assert_eq!(classify(&error), ErrorKind::ConfirmationRequired);
        let report = ErrorReport::new(&error);
        assert_eq!(report.message, "Linking alice/demo needs confirmation.");
        assert_eq!(report.hint, Some("Pass --yes to link it without asking."));
    }

    #[test]
    fn given_yes_when_linking_an_existing_project_then_it_is_the_one_linked() {
        let context = context(&[]);
        let existing = project_response("alice", "demo");

        let linked =
            confirm_existing_project(arguments(&["--yes"]), &existing, context.terminal()).unwrap();

        assert_eq!(linked.to_string(), "alice/demo");
    }

    #[test]
    fn given_a_linked_workspace_when_linking_it_again_then_it_ends_on_the_project_it_is_linked_to()
    {
        let (_folder, workspace) = linked_workspace("alice/demo");
        let context = context(&[]);

        let result = arguments::<LinkWorkspace>(&["--name", "demo"])
            .already_linked(workspace, &context)
            .unwrap();

        assert_eq!(result.summary, "Already linked to alice/demo.");
        assert!(!result.data.created);
        assert!(result.data.url.is_none());
    }

    #[test]
    fn given_a_linked_workspace_when_linking_another_project_without_force_then_it_conflicts() {
        let (_folder, workspace) = linked_workspace("alice/demo");
        let context = context(&[]);

        let error = arguments::<LinkWorkspace>(&["--name", "other"])
            .already_linked(workspace, &context)
            .err()
            .unwrap();

        assert_eq!(classify(&error), ErrorKind::Conflict);
        assert_eq!(
            ErrorReport::new(&error).hint,
            Some("Pass --force to link another project.")
        );
    }
}
