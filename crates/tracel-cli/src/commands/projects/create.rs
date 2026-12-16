use clap::{Args, ValueEnum};
use serde::Serialize;
use tracel_client::console::Client;
use tracel_client::console::metabolic::MetabolicCluster;
use tracel_client::console::project::request::{ProjectType, Visibility};
use tracel_client::console::project::response::ProjectResponse;
use tracel_client::{ApiErrorCode, ClientError};

use crate::command::{Account, Command, Effect};
use crate::commands::init::LinkWorkspace;
use crate::commands::metabolic::{AddNode, ShowStatus};
use crate::console::{Owner, connect, validate_project_name};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind, classify};
use crate::ui::FlowResult;
use crate::workspace::{TracelProject, parse_project};

/// Create a project on the Tracel Console
///
/// The project is private, and no folder is linked to it. A Metabolic project comes with its
/// cluster. It returns the project as the Tracel Console describes it.
#[derive(Args, Debug)]
pub struct CreateProject {
    /// The project's owner, yourself or an organization, and its name
    #[arg(value_name = "NAMESPACE/NAME", value_parser = parse_new_project)]
    pub new_project: TracelProject,
    /// Describe the project
    #[arg(long, value_name = "TEXT")]
    pub description: Option<String>,
    /// What the project is for [default: mlops]
    #[arg(long = "type", value_name = "TYPE", value_enum)]
    pub kind: Option<ProjectKind>,
}

/// What a project is for, as `--type` names it.
#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectKind {
    /// Track experiments, models and datasets, and run jobs
    Mlops,
    /// Serve programs on a cluster of nodes
    Metabolic,
}

impl ProjectKind {
    fn project_type(self) -> ProjectType {
        match self {
            Self::Mlops => ProjectType::Mlops,
            Self::Metabolic => ProjectType::Metabolic,
        }
    }
}

/// The project that was created.
#[derive(Serialize)]
pub struct ProjectCreated {
    pub namespace: String,
    pub name: String,
    pub description: String,
    pub created_by: String,
    pub visibility: Visibility,
    pub project_type: ProjectType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cluster: Option<ClusterCreated>,
}

/// The Metabolic cluster of a project that was just created.
#[derive(Serialize)]
pub struct ClusterCreated {
    pub name: String,
    pub url: String,
}

impl ClusterCreated {
    fn of(cluster: &MetabolicCluster) -> Self {
        Self {
            name: cluster.name().to_string(),
            url: cluster.url().to_string(),
        }
    }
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
            kind,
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
                kind.map(ProjectKind::project_type),
            )
            .map_err(|error| explain_taken_name(error, &new_project, context))?;

        let cluster = match kind {
            Some(ProjectKind::Metabolic) => Some(ClusterCreated::of(
                &cluster_of(&client, &created)
                    .map_err(|error| cluster_not_set_up(error, &created, context))?,
            )),
            _ => None,
        };
        Ok(created_project(created, cluster, context))
    }
}

/// The Metabolic cluster of `project`, which the Tracel Console sets up with the project, or
/// sets up now when it didn't.
fn cluster_of(client: &Client, project: &ProjectResponse) -> Result<MetabolicCluster, ClientError> {
    let (namespace, name) = (&project.namespace_name, &project.project_name);
    match client.metabolic_cluster(namespace, name)? {
        Some(cluster) => Ok(cluster),
        None => client.create_metabolic_cluster(namespace, name),
    }
}

/// The error for a project that exists, but whose cluster couldn't be read or set up.
fn cluster_not_set_up(
    error: ClientError,
    project: &ProjectResponse,
    context: &CliContext,
) -> CliError {
    let path = format!("{}/{}", project.namespace_name, project.project_name);
    let status = context.console_command::<ShowStatus>(&["--project", &path]);
    let error = anyhow::Error::new(error);
    CliError::new(
        classify(&error),
        format!(
            "Created {path}, but couldn't check that its Metabolic cluster is set up: {error:#}"
        ),
    )
    .with_hint(format!("See whether it has one with `{status}`."))
}

/// What creating `project` did, and what comes next: enrolling a node when it has a
/// `cluster`, linking a workspace to it otherwise.
fn created_project(
    project: ProjectResponse,
    cluster: Option<ClusterCreated>,
    context: &CliContext,
) -> FlowResult<ProjectCreated> {
    let path = format!("{}/{}", project.namespace_name, project.project_name);
    let (summary, next) = match &cluster {
        Some(_) => (
            format!("Created {path} and its Metabolic cluster."),
            context.console_command::<AddNode>(&[
                "NODE",
                "--project",
                &path,
                "--secret-file",
                "NODE.sh",
            ]),
        ),
        None => (
            format!("Created {path}."),
            context.workspace_command::<LinkWorkspace>(&[
                "--owner",
                &project.namespace_name,
                "--name",
                &project.project_name,
            ]),
        ),
    };
    let created = ProjectCreated {
        namespace: project.namespace_name,
        name: project.project_name,
        description: project.description,
        created_by: project.created_by,
        visibility: project.visibility,
        project_type: project.project_type,
        cluster,
    };
    FlowResult::new(created, summary).followed_by([next])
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
    use crate::error::ErrorReport;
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
        let result = created_project(project_response("alice", "demo"), None, &context(&[]));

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
        let result = created_project(project_response("alice", "demo"), None, &context(flags));

        assert_eq!(result.next_steps, [next_step]);
    }

    fn created_with_a_cluster(context: &CliContext) -> FlowResult<ProjectCreated> {
        let cluster = ClusterCreated {
            name: "demo".into(),
            url: "https://console.example/alice/demo".into(),
        };
        created_project(project_response("alice", "demo"), Some(cluster), context)
    }

    #[test]
    fn given_a_project_with_a_cluster_when_summing_it_up_then_it_says_both_were_created() {
        let result = created_with_a_cluster(&context(&[]));

        assert_eq!(
            result.summary,
            "Created alice/demo and its Metabolic cluster."
        );
    }

    #[test]
    fn given_a_project_with_a_cluster_when_listing_what_comes_next_then_it_is_adding_a_node_on_the_same_console()
     {
        let result = created_with_a_cluster(&context(&["--dev"]));

        assert_eq!(
            result.next_steps,
            ["tracel metabolic nodes add NODE --project alice/demo --secret-file NODE.sh --dev"]
        );
    }

    #[test]
    fn given_a_cluster_that_could_not_be_checked_when_creating_a_project_then_the_error_says_the_project_exists_and_how_to_see()
     {
        let refusal = api_error(403, ApiErrorCode::LimitReached);

        let error = anyhow::Error::new(cluster_not_set_up(
            refusal,
            &project_response("alice", "demo"),
            &context(&[]),
        ));

        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::LimitReached);
        assert!(
            report.message.starts_with("Created alice/demo, but"),
            "{}",
            report.message
        );
        assert!(
            report
                .hint
                .unwrap()
                .contains("tracel metabolic status --project alice/demo")
        );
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
