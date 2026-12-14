use clap::Args;
use tracel_client::console::project::response::ProjectResponse;

use crate::command::{Account, Command, Effect};
use crate::console::{Owner, connect, validate_project_name};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::helpers::parse_project;
use crate::tools::tracel_config::TracelProject;
use crate::ui::FlowResult;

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

impl Command for CreateProject {
    const NAME: &'static str = "create";
    const EFFECT: Effect = Effect::Write;
    type Scope = Account;
    type Output = FlowResult<ProjectResponse>;

    fn run(self, _: Account, context: &CliContext) -> anyhow::Result<Self::Output> {
        let Self {
            new_project,
            description,
        } = self;
        validate_project_name(&new_project.name)
            .map_err(|message| CliError::new(ErrorKind::Usage, message))?;

        let client = connect(context)?;
        let owner = Owner::named(&client, &new_project.namespace)?;
        let created = owner.create_project(&client, &new_project.name, description.as_deref())?;

        Ok(created_project(created, context))
    }
}

/// What creating `project` did, and how to link a workspace to it.
fn created_project(project: ProjectResponse, context: &CliContext) -> FlowResult<ProjectResponse> {
    let summary = format!(
        "Created {}/{}.",
        project.namespace_name, project.project_name
    );
    let link = context.command(&[
        "init",
        "--owner",
        &project.namespace_name,
        "--name",
        &project.project_name,
    ]);
    FlowResult::new(project, summary).followed_by([link])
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
    use super::*;
    use crate::error::classify;
    use crate::test_support::{context, failure, project_response};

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
    fn given_a_created_project_when_summing_it_up_then_it_suggests_linking_it_on_the_same_console()
    {
        let context = context(&["--dev"]);

        let result = created_project(project_response("alice", "demo"), &context);

        assert_eq!(result.summary, "Created alice/demo.");
        assert_eq!(
            result.next_steps,
            ["tracel init --owner alice --name demo --dev"]
        );
    }
}
