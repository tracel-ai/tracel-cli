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
    /// The project it is asked about.
    pub fn project(&self) -> &Project {
        &self.project
    }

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

    /// Ask for something that may not exist: `None` when the Tracel Console answers that
    /// it isn't there, whether it is the thing or the project that is missing.
    pub fn look_for<T>(
        &self,
        request: impl FnOnce(&Client, &Project) -> Result<T, ClientError>,
    ) -> Result<Option<T>, ClientError> {
        none_when_not_found(request(&self.client, &self.project))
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
            name_what_is_missing(error, wanted.as_ref(), project, context, || {
                look_up(client, project)
            })
        })
    }
}

/// `None` when `answer` says the Tracel Console doesn't have what was asked for.
fn none_when_not_found<T>(answer: Result<T, ClientError>) -> Result<Option<T>, ClientError> {
    match answer {
        Ok(found) => Ok(Some(found)),
        Err(error) if error.is_not_found() => Ok(None),
        Err(error) => Err(error),
    }
}

fn look_up(client: &Client, project: &Project) -> Result<(), ClientError> {
    client
        .get_project(&project.namespace, &project.name)
        .map(drop)
}

/// What the Tracel Console's answer says it doesn't have.
enum Answer<'a> {
    /// The resource, or what it is within.
    Wanted(&'a Resource),
    /// The files it stores for the resource, which it has.
    Files(&'a Resource),
    Project,
    /// Nothing the command asked about.
    Nothing,
}

impl Answer<'_> {
    /// Build the error for `error`, the answer this was read from.
    fn into_error(
        self,
        error: ClientError,
        project: &Project,
        context: &CliContext,
    ) -> anyhow::Error {
        match self {
            Self::Wanted(missing) => missing.missing_from(project, context).into(),
            Self::Files(wanted) => wanted.files_missing().into(),
            Self::Nothing => error.into(),
            Self::Project => project_is_missing(error, project, context),
        }
    }
}

/// Say the project is missing, with the code of `error`, the answer that said so: scripts
/// read the code.
fn project_is_missing(
    error: ClientError,
    project: &Project,
    context: &CliContext,
) -> anyhow::Error {
    let error = anyhow::Error::new(error);
    let mut missing = missing_project(project, &project.source, context);
    missing.kind = classify(&error);
    missing.into()
}

/// Read what the Tracel Console doesn't have from its answer: `wanted` when the answer says
/// so, or when it says nothing and the project is there, or `project` when the answer says
/// nothing and `look_up_project` doesn't find it.
fn read_answer<'a>(
    error: &ClientError,
    wanted: Option<&'a Resource>,
    look_up_project: impl FnOnce() -> Result<(), ClientError>,
) -> Answer<'a> {
    wanted
        .and_then(|wanted| says_what_is_missing(error, wanted))
        .unwrap_or_else(|| read_silent_answer(error, wanted, look_up_project))
}

/// What `error` itself says the Tracel Console doesn't have of `wanted`.
fn says_what_is_missing<'a>(error: &ClientError, wanted: &'a Resource) -> Option<Answer<'a>> {
    match error {
        ClientError::NotFoundWithCode(ApiErrorCode::ObjectStorageFile) => {
            Some(Answer::Files(wanted))
        }
        _ => wanted.missing_in(error).map(Answer::Wanted),
    }
}

/// What the Tracel Console doesn't have when its answer doesn't say: the project, when
/// `look_up_project` doesn't find it, else `wanted`, when the answer says nothing is there.
fn read_silent_answer<'a>(
    error: &ClientError,
    wanted: Option<&'a Resource>,
    look_up_project: impl FnOnce() -> Result<(), ClientError>,
) -> Answer<'a> {
    if !may_be_about_the_project(error) {
        return Answer::Nothing;
    }
    match look_up_project() {
        Err(not_found) if not_found.is_not_found() => Answer::Project,
        Ok(()) => wanted
            .filter(|_| says_nothing_is_there(error))
            .map_or(Answer::Nothing, Answer::Wanted),
        Err(_) => Answer::Nothing,
    }
}

/// Turn the Tracel Console's answer into an error that names what it doesn't have. Other
/// errors stay as they are.
fn name_what_is_missing(
    error: ClientError,
    wanted: Option<&Resource>,
    project: &Project,
    context: &CliContext,
    look_up_project: impl FnOnce() -> Result<(), ClientError>,
) -> anyhow::Error {
    read_answer(&error, wanted, look_up_project).into_error(error, project, context)
}

/// Whether the Tracel Console answered that it doesn't have something, without saying what.
fn says_nothing_is_there(error: &ClientError) -> bool {
    matches!(
        error,
        ClientError::NotFound | ClientError::NotFoundWithCode(ApiErrorCode::Unknown)
    )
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
        Resource::new(
            ApiErrorCode::Dataset,
            "dataset 'images'",
            "datasets",
            ["datasets", "list"],
        )
    }

    #[test]
    fn given_an_answer_with_what_was_asked_for_when_looking_for_it_then_it_is_found() {
        let found = none_when_not_found(Ok(7));

        assert_eq!(found.unwrap(), Some(7));
    }

    #[rstest]
    #[case::not_found(ClientError::NotFound)]
    #[case::not_found_with_code(ClientError::NotFoundWithCode(ApiErrorCode::Model))]
    fn given_an_answer_that_it_is_not_there_when_looking_for_it_then_there_is_nothing(
        #[case] answer: ClientError,
    ) {
        let found = none_when_not_found::<u32>(Err(answer));

        assert_eq!(found.unwrap(), None);
    }

    #[test]
    fn given_a_refusal_when_looking_for_something_then_the_refusal_stays() {
        let found = none_when_not_found::<u32>(Err(api_error(403, ApiErrorCode::Unknown)));

        assert!(matches!(found, Err(ClientError::ApiError { .. })));
    }

    fn not_looked_up() -> Result<(), ClientError> {
        panic!("the project was looked up")
    }

    #[test]
    fn given_an_answer_about_the_resource_when_naming_what_is_missing_then_it_is_the_resource() {
        let answer = ClientError::NotFoundWithCode(ApiErrorCode::Dataset);
        let context = context(&["--project", "alice/demo", "--staging", "2"]);

        let error = name_what_is_missing(answer, Some(&images()), &demo(), &context, not_looked_up);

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
            name_what_is_missing(answer, Some(&images()), &demo(), &context(&[]), no_project);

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
    #[case::not_found(ClientError::NotFound)]
    #[case::unknown_code(ClientError::NotFoundWithCode(ApiErrorCode::Unknown))]
    fn given_an_answer_about_nothing_and_a_project_that_exists_when_naming_what_is_missing_then_it_is_the_resource(
        #[case] answer: ClientError,
    ) {
        let project_exists = || Ok(());

        let error = name_what_is_missing(
            answer,
            Some(&images()),
            &demo(),
            &context(&[]),
            project_exists,
        );

        let report = ErrorReport::new(&error);
        assert_eq!(report.message, "No dataset 'images' in alice/demo.");
        assert_eq!(classify(&error), ErrorKind::NotFound);
    }

    #[test]
    fn given_a_refusal_about_nothing_and_a_project_that_exists_when_naming_what_is_missing_then_the_answer_stays()
     {
        let answer = api_error(403, ApiErrorCode::Unknown);
        let project_exists = || Ok(());

        let error = name_what_is_missing(
            answer,
            Some(&images()),
            &demo(),
            &context(&[]),
            project_exists,
        );

        assert!(error.is::<ClientError>(), "{error:?}");
    }

    #[test]
    fn given_the_stored_files_are_missing_when_naming_what_is_missing_then_it_says_so_of_the_resource()
     {
        let answer = ClientError::NotFoundWithCode(ApiErrorCode::ObjectStorageFile);

        let error = name_what_is_missing(
            answer,
            Some(&images()),
            &demo(),
            &context(&[]),
            not_looked_up,
        );

        assert_eq!(classify(&error), ErrorKind::NotFound);
        assert_eq!(
            ErrorReport::new(&error).message,
            "The files of dataset 'images' are missing from the Tracel Console's storage."
        );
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
            Some(&images()),
            &demo(),
            &context(&[]),
            not_looked_up,
        );

        assert!(error.is::<ClientError>(), "{error:?}");
    }
}
