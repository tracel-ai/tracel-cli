use clap::Args;
use serde::Serialize;
use tracel_client::console::project::request::Visibility;
use tracel_client::console::project::response::ProjectResponse;
use tracel_client::{ApiErrorCode, ClientError};

use crate::command::{Account, Command, Effect};
use crate::commands::init::LinkWorkspace;
use crate::console::{Owner, connect, validate_project_name};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::FlowResult;
use crate::workspace::{TracelProject, parse_project};

/// Create a project on the Tracel Console
///
/// The project is private, and no folder is linked to it. It returns the project as the
/// Tracel Console describes it.
#[derive(Args, Debug)]
pub struct CreateProject {
    /// The project's owner, yourself or an organization, and its name
    #[arg(value_name = "NAMESPACE/NAME", value_parser = parse_new_project)]
    pub new_project: TracelProject,
    /// Describe the project
    #[arg(long, value_name = "TEXT")]
    pub description: Option<String>,
}

/// The project that was created.
#[derive(Serialize)]
pub struct ProjectCreated {
    pub namespace: String,
    pub name: String,
    pub description: String,
    pub created_by: String,
    pub visibility: Visibility,
}

impl Command for CreateProject {
    const NAME: &'static str = "create";
    const EFFECT: Effect = Effect::Write;
    type Scope = Account;
    type Output = FlowResult<ProjectCreated>;

    fn run(self, _: Account, context: &CliContext) -> anyhow::Result<Self::Output> {
        let Self {
            new_project,
            description,
        } = self;
        validate_project_name(&new_project.name)
            .map_err(|message| CliError::new(ErrorKind::Usage, message))?;

        let client = connect(context)?;
        let owner = Owner::named(&client, &new_project.namespace, ErrorKind::NotFound)?;
        let created = owner
            .create_project(
                &client,
                &new_project.name,
                description.as_deref().unwrap_or_default(),
            )
            .map_err(|error| explain_taken_name(error, &new_project, context))?;

        Ok(created_project(created, context))
    }
}

/// What creating `project` did, and how to link a workspace to it.
fn created_project(project: ProjectResponse, context: &CliContext) -> FlowResult<ProjectCreated> {
    let summary = format!(
        "Created {}/{}.",
        project.namespace_name, project.project_name
    );
    let link = context.workspace_command::<LinkWorkspace>(&[
        "--owner",
        &project.namespace_name,
        "--name",
        &project.project_name,
    ]);
    let created = ProjectCreated {
        namespace: project.namespace_name,
        name: project.project_name,
        description: project.description,
        created_by: project.created_by,
        visibility: project.visibility,
    };
    FlowResult::new(created, summary).followed_by([link])
}

/// Say that `project` exists, when that is why the Tracel Console refused to create it.
fn explain_taken_name(
    error: anyhow::Error,
    project: &TracelProject,
    context: &CliContext,
) -> anyhow::Error {
    if is_taken_name(&error) {
        already_exists(project, context).into()
    } else {
        error
    }
}

fn is_taken_name(error: &anyhow::Error) -> bool {
    let code = error
        .downcast_ref::<ClientError>()
        .and_then(ClientError::code);
    matches!(code, Some(ApiErrorCode::ProjectAlreadyExists))
}

fn already_exists(project: &TracelProject, context: &CliContext) -> CliError {
    let link = context.workspace_command::<LinkWorkspace>(&[
        "--owner",
        &project.namespace,
        "--name",
        &project.name,
    ]);
    CliError::new(
        ErrorKind::Conflict,
        format!("Project {project} already exists."),
    )
    .with_hint(format!("Link a workspace to it with `{link}`."))
}

/// Read the `<namespace>/<name>` of a project that doesn't exist yet.
fn parse_new_project(value: &str) -> Result<TracelProject, CliError> {
    parse_project(value).map_err(|_| {
        CliError::new(
            ErrorKind::Usage,
            format!("A project is named <namespace>/<name>, not '{value}'."),
        )
    })
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::{ErrorReport, classify};
    use crate::test_support::{api_error, context, failure, project_response};

    fn alice_demo() -> TracelProject {
        TracelProject {
            namespace: "alice".into(),
            name: "demo".into(),
        }
    }

    fn refused_with(status: u16, code: ApiErrorCode) -> anyhow::Error {
        anyhow::Error::new(api_error(status, code)).context("Can't create project alice/demo")
    }

    #[test]
    fn given_a_value_that_is_not_namespace_slash_name_when_parsing_a_new_project_then_the_error_names_it()
     {
        let error = parse_new_project("demo").unwrap_err();

        assert_eq!(error.kind, ErrorKind::Usage);
        assert!(error.to_string().contains("'demo'"), "{error}");
        assert!(!error.to_string().contains("--project"), "{error}");
    }

    #[test]
    fn given_a_name_the_console_refuses_when_creating_a_project_then_it_fails_before_a_login() {
        let error = failure(&["projects", "create", "alice/my project"]);

        assert_eq!(classify(&error), ErrorKind::Usage);
        assert!(error.to_string().contains("letters, digits"), "{error}");
    }

    #[test]
    fn given_a_created_project_when_summing_it_up_then_it_says_what_was_created() {
        let result = created_project(project_response("alice", "demo"), &context(&[]));

        assert_eq!(result.summary, "Created alice/demo.");
    }

    #[rstest]
    #[case::nothing(&[], "tracel init --owner alice --name demo")]
    #[case::folder_and_environment(
        &["-C", "training", "--dev"],
        "tracel init --owner alice --name demo -C training --dev"
    )]
    #[case::project_of_another_flag(&["--project", "bob/x"], "tracel init --owner alice --name demo")]
    fn given_flags_that_say_where_to_work_when_creating_a_project_then_the_next_step_repeats_only_the_folder_and_environment(
        #[case] flags: &[&str],
        #[case] next_step: &str,
    ) {
        let result = created_project(project_response("alice", "demo"), &context(flags));

        assert_eq!(result.next_steps, [next_step]);
    }

    #[test]
    fn given_a_name_the_console_says_is_taken_when_creating_a_project_then_it_conflicts_naming_it()
    {
        let refusal = refused_with(409, ApiErrorCode::ProjectAlreadyExists);

        let error = explain_taken_name(refusal, &alice_demo(), &context(&[]));

        assert_eq!(classify(&error), ErrorKind::Conflict);
        assert_eq!(
            ErrorReport::new(&error).message,
            "Project alice/demo already exists."
        );
    }

    #[test]
    fn given_a_name_that_is_taken_when_creating_a_project_then_the_hint_links_it_in_the_same_folder_and_console()
     {
        let refusal = refused_with(409, ApiErrorCode::ProjectAlreadyExists);
        let context = context(&["-C", "training", "--project", "bob/x", "--dev"]);

        let error = explain_taken_name(refusal, &alice_demo(), &context);

        assert_eq!(
            ErrorReport::new(&error).hint,
            Some(
                "Link a workspace to it with `tracel init --owner alice --name demo -C training --dev`."
            )
        );
    }

    #[test]
    fn given_another_refusal_when_creating_a_project_then_it_is_left_as_it_is() {
        let refusal = refused_with(403, ApiErrorCode::LimitReached);

        let error = explain_taken_name(refusal, &alice_demo(), &context(&[]));

        assert_eq!(error.to_string(), "Can't create project alice/demo");
    }
}
