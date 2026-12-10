use tracel_client::console::Client;
use tracel_client::{ApiErrorCode, ClientError};

use super::{Resource, connect};
use crate::command::Project;
use crate::context::CliContext;
use crate::error::classify;
use crate::helpers::missing_project;

/// The Tracel Console, asked about one project.
pub struct ProjectConsole<'a> {
    client: Client,
    project: Project,
    context: &'a CliContext,
}

impl Project {
    /// Connect to the Tracel Console to ask about this project, logging in first when
    /// there is no login and the user can answer.
    pub fn connect(self, context: &CliContext) -> anyhow::Result<ProjectConsole<'_>> {
        Ok(ProjectConsole::new(connect(context)?, self, context))
    }
}

impl<'a> ProjectConsole<'a> {
    /// Ask about `project` with a client that is already connected.
    pub fn new(client: Client, project: Project, context: &'a CliContext) -> Self {
        Self {
            client,
            project,
            context,
        }
    }
}

impl ProjectConsole<'_> {
    /// Ask about the project as a whole, such as for a list of what it holds. When the
    /// Tracel Console doesn't have the project, the error says so.
    pub fn ask<T>(
        &self,
        request: impl FnOnce(&Client, &Project) -> Result<T, ClientError>,
    ) -> anyhow::Result<T> {
        self.request(None, request)
    }

    /// Ask for `wanted`. When the Tracel Console doesn't have it, the error names what is
    /// missing, be it `wanted` or the project, and the command that lists what exists.
    pub fn find<T>(
        &self,
        wanted: Resource,
        request: impl FnOnce(&Client, &Project) -> Result<T, ClientError>,
    ) -> anyhow::Result<T> {
        self.request(Some(wanted), request)
    }

    fn request<T>(
        &self,
        wanted: Option<Resource>,
        request: impl FnOnce(&Client, &Project) -> Result<T, ClientError>,
    ) -> anyhow::Result<T> {
        let Self {
            client,
            project,
            context,
        } = self;
        request(client, project).map_err(|error| {
            name_what_is_missing(error, wanted, project, context, || {
                client
                    .get_project(&project.namespace, &project.name)
                    .map(drop)
            })
        })
    }
}

/// Turn the Tracel Console's answer into an error that names what it doesn't have: `wanted`
/// when the answer says so, or `project` when the answer doesn't say what it is about and
/// `look_up_project` doesn't find it. Other errors stay as they are.
fn name_what_is_missing(
    error: ClientError,
    wanted: Option<Resource>,
    project: &Project,
    context: &CliContext,
    look_up_project: impl FnOnce() -> Result<(), ClientError>,
) -> anyhow::Error {
    if let Some(wanted) = wanted.filter(|wanted| wanted.is_missing(&error)) {
        return wanted.missing_from(project, context).into();
    }
    let project_is_missing = may_be_about_the_project(&error)
        && look_up_project().is_err_and(|error| error.is_not_found());
    let error = anyhow::Error::new(error);
    if !project_is_missing {
        return error;
    }
    let mut missing = missing_project(project, &project.source, context);
    // Scripts read the code, so it stays the one of the answer.
    missing.kind = classify(&error);
    missing.into()
}

/// Whether the Tracel Console turned a request down without saying over what. A project it
/// doesn't have, or doesn't let the user read, is a 404 or a 403 depending on the request.
fn may_be_about_the_project(error: &ClientError) -> bool {
    match error {
        ClientError::NotFound | ClientError::NotFoundWithCode(ApiErrorCode::Unknown) => true,
        ClientError::ApiError { status, body } => {
            status.as_u16() == 403 && matches!(body.code, ApiErrorCode::Unknown)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::{ErrorKind, ErrorReport};
    use crate::helpers::ProjectSource;
    use crate::test_support::{api_error, context};

    fn demo() -> Project {
        Project {
            namespace: "alice".into(),
            name: "demo".into(),
            source: ProjectSource::Flag,
        }
    }

    fn images() -> Resource {
        Resource {
            code: ApiErrorCode::Dataset,
            name: "dataset 'images'".into(),
            plural: "datasets",
            listed_by: &["datasets", "list"],
        }
    }

    fn not_looked_up() -> Result<(), ClientError> {
        panic!("the project was looked up")
    }

    #[test]
    fn given_an_answer_about_the_resource_when_naming_what_is_missing_then_it_is_the_resource() {
        let answer = ClientError::NotFoundWithCode(ApiErrorCode::Dataset);
        let context = context(&["--project", "alice/demo", "--staging", "2"]);

        let error = name_what_is_missing(answer, Some(images()), &demo(), &context, not_looked_up);

        let report = ErrorReport::new(&error);
        assert_eq!(report.message, "No dataset 'images' in alice/demo.");
        assert_eq!(
            report.hint,
            Some("List datasets with `tracel datasets list --project alice/demo --staging 2`.")
        );
        assert_eq!(classify(&error), ErrorKind::NotFound);
    }

    #[rstest]
    #[case::not_found(ClientError::NotFound, ErrorKind::NotFound)]
    #[case::unknown_code(
        ClientError::NotFoundWithCode(ApiErrorCode::Unknown),
        ErrorKind::NotFound
    )]
    #[case::refused(api_error(403, ApiErrorCode::Unknown), ErrorKind::Forbidden)]
    fn given_an_answer_about_nothing_and_no_such_project_when_naming_what_is_missing_then_it_is_the_project(
        #[case] answer: ClientError,
        #[case] kind: ErrorKind,
    ) {
        let no_project = || Err(ClientError::NotFound);

        let error =
            name_what_is_missing(answer, Some(images()), &demo(), &context(&[]), no_project);

        let report = ErrorReport::new(&error);
        assert!(
            report.message.contains("project alice/demo"),
            "{}",
            report.message
        );
        assert!(report.hint.unwrap().contains("tracel project list"));
        assert_eq!(classify(&error), kind);
    }

    #[rstest]
    #[case::project_found(|| Ok(()))]
    #[case::console_unreachable(|| Err(ClientError::InternalServerError))]
    fn given_an_answer_about_nothing_and_a_project_that_may_exist_when_naming_what_is_missing_then_the_answer_stays(
        #[case] look_up: fn() -> Result<(), ClientError>,
    ) {
        let answer = api_error(403, ApiErrorCode::Unknown);

        let error = name_what_is_missing(answer, None, &demo(), &context(&[]), look_up);

        assert!(error.is::<ClientError>(), "{error:?}");
    }

    #[rstest]
    #[case::unauthenticated(ClientError::Unauthenticated)]
    #[case::server_error(ClientError::InternalServerError)]
    #[case::limit_reached(api_error(403, ApiErrorCode::LimitReached))]
    #[case::another_resource(ClientError::NotFoundWithCode(ApiErrorCode::Model))]
    fn given_an_answer_about_something_else_when_naming_what_is_missing_then_it_stays(
        #[case] answer: ClientError,
    ) {
        let error = name_what_is_missing(
            answer,
            Some(images()),
            &demo(),
            &context(&[]),
            not_looked_up,
        );

        assert!(error.is::<ClientError>(), "{error:?}");
    }
}
