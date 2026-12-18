use anyhow::Context;
use clap::Args;
use serde::Serialize;
use tracel_client::console::Client;
use tracel_client::console::project::response::ProjectResponse;
use url::Url;

use super::run::RunJob;
use crate::command::{Command, Effect, Local};
use crate::console::{Owner, connect, validate_project_name};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::{FlowResult, Layout, Terminal, Unanswered};
use crate::workspace::{
    ProjectContext, TracelProject, WorkspaceInfo, linked_project_to_keep, parse_project_argument,
    require_cargo_workspace,
};

/// Link the workspace to a Tracel Console project
///
/// Writes the project to `tracel.toml` at the root of the Cargo workspace, where the other
/// commands find it. A project the Tracel Console doesn't have fails with `NOT_FOUND`, unless
/// `--create` creates it. Without a project, it asks for its owner and name on a terminal, and
/// fails with `USAGE` elsewhere.
///
/// A workspace that is already linked stays linked: naming the same project, or none, changes
/// nothing, and naming another fails with `CONFLICT` unless `--force` replaces the link.
#[derive(Args, Debug)]
pub struct LinkWorkspace {
    /// The project to link; without it, a terminal asks for its owner and name
    #[arg(value_name = "NAMESPACE/NAME", value_parser = parse_project_argument)]
    pub target: Option<TracelProject>,
    /// Create the project if the Tracel Console has none by that name
    #[arg(long)]
    pub create: bool,
    /// Describe a project it creates
    #[arg(long, requires = "create", value_name = "TEXT")]
    pub description: Option<String>,
    /// Relink a workspace that is already linked
    #[arg(long, short = 'f')]
    pub force: bool,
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
    const NAME: &'static str = "link";
    const EFFECT: Effect = Effect::Write;
    const RETURNS: &'static str = "The `namespace` and `name` of the project, whether it was `created`, and its `url`, which is null when the workspace was already linked.";
    type Scope = Local;
    type Output = FlowResult<ProjectLinked>;

    fn layout(&self) -> Layout {
        Layout::flow("Link this workspace to a Tracel Console project")
    }

    fn run(self, _: Local, context: &CliContext) -> anyhow::Result<Self::Output> {
        if let Some(target) = &self.target {
            validate_project_name(&target.name)
                .map_err(|message| CliError::new(ErrorKind::Usage, message))?;
        }
        if let Some(workspace) = linked_project_to_keep(self.force)? {
            return self.already_linked(workspace, context);
        }
        let client = connect(context)?;
        self.link(context, &client)
    }
}

impl LinkWorkspace {
    /// End on the project `workspace` is linked to, unless the argument names another.
    fn already_linked(
        &self,
        workspace: ProjectContext,
        context: &CliContext,
    ) -> anyhow::Result<FlowResult<ProjectLinked>> {
        let linked = workspace.get_project();
        if self.target.as_ref().is_some_and(|target| target != linked) {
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

    /// Link the workspace to the project the argument or prompts choose, creating it with
    /// `--create` when the Tracel Console has none by that name.
    fn link(
        self,
        context: &CliContext,
        client: &Client,
    ) -> anyhow::Result<FlowResult<ProjectLinked>> {
        let workspace_info = require_cargo_workspace()?;
        let terminal = context.terminal();

        let (owner, target) = match self.target {
            Some(target) => (
                Owner::named(client, &target.namespace, ErrorKind::NotFound)?,
                target,
            ),
            None => choose_project(client, &workspace_info, terminal)?,
        };

        let created = match existing_project(client, &target)? {
            Some(_) => false,
            None if self.create => {
                let description = self.description.unwrap_or_default();
                owner.create_project(client, &target.name, &description, None)?;
                true
            }
            None => return Err(missing(&target, self.force, context).into()),
        };

        ProjectContext::link(target.clone(), &workspace_info.get_manifest_path())?;

        let url = context
            .web_console()
            .join(&owner.project_path(&target.name))?;
        Ok(linked(target, created, &url, context))
    }
}

/// What linking `project` did, and what to run next in the workspace it is linked to.
fn linked(
    project: TracelProject,
    created: bool,
    url: &Url,
    context: &CliContext,
) -> FlowResult<ProjectLinked> {
    let link = context.terminal().format_url(url);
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
    FlowResult::new(linked, summary).followed_by([context.workspace_command::<RunJob>(&["--list"])])
}

/// Ask the user for the owner and name of the project to link, the workspace's name by
/// default.
fn choose_project(
    client: &Client,
    workspace_info: &WorkspaceInfo,
    terminal: &Terminal,
) -> anyhow::Result<(Owner, TracelProject)> {
    let user = client.user();
    let unanswered = || {
        Unanswered::new(
            "Linking needs a project.",
            format!(
                "Pass <namespace>/<name>, such as {}/{}.",
                user.namespace, workspace_info.workspace_name
            ),
        )
    };
    let organizations = client.get_user_organizations()?.organizations;
    let mut owners = vec![(
        Owner::User(user.namespace.clone()),
        format!("{} (you)", user.username),
        "",
    )];
    owners.extend(organizations.into_iter().map(|organization| {
        (
            Owner::Organization(organization.namespace),
            organization.name,
            "",
        )
    }));
    let owner = terminal.select("Owner", &owners, None, unanswered())?;
    let name = prompt_project_name(&workspace_info.workspace_name, terminal, unanswered())?;
    let project = TracelProject {
        namespace: owner.name().to_string(),
        name,
    };
    Ok((owner, project))
}

/// Ask for a project name, `workspace_name` by default.
fn prompt_project_name(
    workspace_name: &str,
    terminal: &Terminal,
    unanswered: Unanswered,
) -> anyhow::Result<String> {
    let input = terminal.input_validated("Project name", workspace_name, unanswered, |input| {
        if input.is_empty() {
            return Ok(());
        }
        validate_project_name(input)
    })?;
    let name = if input.is_empty() {
        workspace_name.to_string()
    } else {
        input
    };
    validate_project_name(&name).map_err(|message| CliError::new(ErrorKind::Usage, message))?;
    Ok(name)
}

/// The project `target` names, if the Tracel Console has it.
fn existing_project(
    client: &Client,
    target: &TracelProject,
) -> anyhow::Result<Option<ProjectResponse>> {
    match client.get_project(&target.namespace, &target.name) {
        Ok(project) => Ok(Some(project)),
        Err(e) if e.is_not_found() => Ok(None),
        Err(e) => Err(e).with_context(|| format!("Can't look up {target}")),
    }
}

/// The error for a project to link that the Tracel Console doesn't have, with the command
/// that creates it.
fn missing(target: &TracelProject, force: bool, context: &CliContext) -> CliError {
    let path = target.to_string();
    let mut arguments = vec![path.as_str(), "--create"];
    if force {
        arguments.push("--force");
    }
    let create = context.workspace_command::<LinkWorkspace>(&arguments);
    CliError::new(
        ErrorKind::NotFound,
        format!("No project {target} on the Tracel Console."),
    )
    .with_hint(format!("Create it with `{create}`."))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::{ErrorReport, classify};
    use crate::test_support::{arguments, context, failure, linked_workspace};

    fn alice_demo() -> TracelProject {
        TracelProject {
            namespace: "alice".into(),
            name: "demo".into(),
        }
    }

    #[rstest]
    #[case::nothing(&[], false, "tracel link alice/demo --create")]
    #[case::relinking(&[], true, "tracel link alice/demo --create --force")]
    #[case::folder_and_environment(
        &["-C", "training", "--project", "bob/x", "--dev"],
        false,
        "tracel link alice/demo --create -C training --dev"
    )]
    fn given_a_project_the_console_does_not_have_when_linking_then_the_hint_creates_it(
        #[case] flags: &[&str],
        #[case] force: bool,
        #[case] create: &str,
    ) {
        let error = anyhow::Error::new(missing(&alice_demo(), force, &context(flags)));

        assert_eq!(classify(&error), ErrorKind::NotFound);
        assert_eq!(
            ErrorReport::new(&error).hint,
            Some(format!("Create it with `{create}`.").as_str())
        );
    }

    #[test]
    fn given_a_name_the_console_refuses_when_linking_then_it_fails_before_a_login() {
        let error = failure(&["link", "alice/my project"]);

        assert_eq!(classify(&error), ErrorKind::Usage);
    }

    #[rstest]
    #[case::nothing(&[], "tracel run --list")]
    #[case::folder(&["-C", "training"], "tracel run --list -C training")]
    #[case::environment(&["--staging", "2"], "tracel run --list --staging 2")]
    #[case::project_of_another_flag(&["--project", "bob/x"], "tracel run --list")]
    fn given_flags_that_say_where_to_work_when_linked_then_the_next_step_repeats_only_the_folder_and_environment(
        #[case] flags: &[&str],
        #[case] next_step: &str,
    ) {
        let context = context(flags);
        let url = Url::parse("http://localhost:9000/users/alice/projects/demo").unwrap();

        let result = linked(alice_demo(), true, &url, &context);

        assert_eq!(result.next_steps, [next_step]);
    }

    #[rstest]
    #[case::no_argument(&[])]
    #[case::the_same_project(&["alice/demo"])]
    fn given_a_linked_workspace_when_linking_it_again_then_it_ends_on_the_project_it_is_linked_to(
        #[case] args: &[&str],
    ) {
        let (_folder, workspace) = linked_workspace("alice/demo");
        let context = context(&[]);

        let result = arguments::<LinkWorkspace>(args)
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

        let error = arguments::<LinkWorkspace>(&["alice/other"])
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
