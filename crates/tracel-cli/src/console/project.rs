use anyhow::Context;
use tracel_client::console::Client;
use tracel_client::{ApiErrorCode, ClientError};

use super::{Resource, connect, missing_project};
use crate::command::Project;
use crate::context::CliContext;
use crate::error::classify;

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

    /// Connect as [`connect`](Self::connect) does, once the Tracel Console is found to have
    /// the project. When it doesn't, the error says so as one that names it does.
    pub fn connect_existing(self, context: &CliContext) -> anyhow::Result<ProjectConsole<'_>> {
        let client = connect(context)?;
        match look_up(&client, &self) {
            Ok(()) => Ok(ProjectConsole::new(client, self, context)),
            Err(error) if error.is_not_found() => Err(missing_project(&self, context).into()),
            Err(error) => Err(error).with_context(|| format!("Can't look up {self}")),
        }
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

    /// The client it asks with, for a request whose errors the command reads itself.
    pub fn client(&self) -> &Client {
        &self.client
    }

    /// Ask about the project as a whole, such as for a list of what it holds. When the
    /// Tracel Console doesn't have the project, the error says so.
    pub fn ask<T>(
        &self,
        request: impl FnOnce(&Client, &Project) -> Result<T, ClientError>,
    ) -> anyhow::Result<T> {
        self.request(Subject::Project, request)
    }

    /// Ask for `wanted`. When the Tracel Console doesn't have it, the error names what is
    /// missing, be it `wanted` or the project, and the command that lists what exists.
    pub fn find<T>(
        &self,
        wanted: Resource,
        request: impl FnOnce(&Client, &Project) -> Result<T, ClientError>,
    ) -> anyhow::Result<T> {
        self.request(Subject::Resource(wanted), request)
    }

    /// Ask for something of `resource`, such as the logs of a job. Only an answer with the
    /// code of `resource` says it is missing, since any other 404 may be about what was
    /// asked for.
    pub fn ask_about<T>(
        &self,
        resource: Resource,
        request: impl FnOnce(&Client, &Project) -> Result<T, ClientError>,
    ) -> anyhow::Result<T> {
        self.request(Subject::PartOf(resource), request)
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
        subject: Subject,
        request: impl FnOnce(&Client, &Project) -> Result<T, ClientError>,
    ) -> anyhow::Result<T> {
        let Self {
            client,
            project,
            context,
        } = self;
        request(client, project).map_err(|error| {
            name_what_is_missing(error, &subject, project, context, || {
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

/// What a request is about, which says what a 404 without a code means.
enum Subject {
    /// The project as a whole.
    Project,
    /// The resource itself: a 404 without a code says it isn't there.
    Resource(Resource),
    /// Something of the resource, such as the logs of a job: a 404 without a code may be
    /// about that.
    PartOf(Resource),
}

impl Subject {
    /// The resource the request is about, or something of it.
    fn resource(&self) -> Option<&Resource> {
        match self {
            Self::Project => None,
            Self::Resource(resource) | Self::PartOf(resource) => Some(resource),
        }
    }

    /// The resource that a 404 without a code says isn't there.
    fn resource_a_plain_404_is_about(&self) -> Option<&Resource> {
        match self {
            Self::Resource(resource) => Some(resource),
            Self::Project | Self::PartOf(_) => None,
        }
    }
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
    let mut missing = missing_project(project, context);
    missing.kind = classify(&error);
    missing.into()
}

/// Read what the Tracel Console doesn't have from its answer: the project or the resource
/// when the answer says so, the resource when it says nothing and the request was for the
/// resource itself, or the project when the answer says nothing and `look_up_project` doesn't
/// find it.
fn read_answer<'a>(
    error: &ClientError,
    subject: &'a Subject,
    look_up_project: impl FnOnce() -> Result<(), ClientError>,
) -> Answer<'a> {
    if says_the_project_is_missing(error) {
        return Answer::Project;
    }
    subject
        .resource()
        .and_then(|wanted| says_what_is_missing(error, wanted))
        .unwrap_or_else(|| read_silent_answer(error, subject, look_up_project))
}

/// What `error` itself says the Tracel Console doesn't have of `wanted`.
fn says_what_is_missing<'a>(error: &ClientError, wanted: &'a Resource) -> Option<Answer<'a>> {
    says_files_are_missing(error)
        .then_some(Answer::Files(wanted))
        .or_else(|| wanted.missing_in(error).map(Answer::Wanted))
}

/// Whether the Tracel Console answered that it doesn't have the project.
fn says_the_project_is_missing(error: &ClientError) -> bool {
    matches!(error, ClientError::NotFoundWithCode(ApiErrorCode::Project))
}

/// Whether the Tracel Console answered that it doesn't have the files it stores for a
/// resource.
fn says_files_are_missing(error: &ClientError) -> bool {
    matches!(
        error,
        ClientError::NotFoundWithCode(ApiErrorCode::ObjectStorageFile)
    )
}

/// What the Tracel Console doesn't have when its answer doesn't say: the project, when
/// `look_up_project` doesn't find it, else the resource the request is for, when the answer
/// says nothing is there, whether or not the project could be looked up.
fn read_silent_answer<'a>(
    error: &ClientError,
    subject: &'a Subject,
    look_up_project: impl FnOnce() -> Result<(), ClientError>,
) -> Answer<'a> {
    if !may_be_about_the_project(error) {
        return Answer::Nothing;
    }
    match look_up_project() {
        Err(not_found) if not_found.is_not_found() => Answer::Project,
        Ok(()) | Err(_) => subject
            .resource_a_plain_404_is_about()
            .filter(|_| says_nothing_is_there(error))
            .map_or(Answer::Nothing, Answer::Wanted),
    }
}

/// Turn the Tracel Console's answer into an error that names what it doesn't have. Other
/// errors stay as they are.
fn name_what_is_missing(
    error: ClientError,
    subject: &Subject,
    project: &Project,
    context: &CliContext,
    look_up_project: impl FnOnce() -> Result<(), ClientError>,
) -> anyhow::Error {
    read_answer(&error, subject, look_up_project).into_error(error, project, context)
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
    says_nothing_is_there(error) || refuses_without_saying_over_what(error)
}

/// Whether the Tracel Console answered 403 without a code.
fn refuses_without_saying_over_what(error: &ClientError) -> bool {
    matches!(
        error,
        ClientError::ApiError { status, body }
            if status.as_u16() == 403 && matches!(body.code, ApiErrorCode::Unknown)
    )
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::command::{Greet, Sing, Suggestion};
    use crate::error::{ErrorKind, ErrorReport};
    use crate::test_support::{api_error, context};
    use crate::workspace::ProjectSource;

    fn demo() -> Project {
        Project {
            namespace: "alice".into(),
            name: "demo".into(),
            source: ProjectSource::Flag,
        }
    }

    fn images() -> Resource {
        Resource {
            codes: vec![ApiErrorCode::Dataset],
            name: "dataset 'images'".into(),
            plural: "datasets",
            listed_by: Suggestion::of::<Greet>(&[]),
            within: None,
        }
    }

    fn version_of_weights() -> Resource {
        Resource {
            codes: vec![ApiErrorCode::ModelVersion],
            name: "version 7".into(),
            plural: "versions",
            listed_by: Suggestion::of::<Sing>(&["weights"]),
            within: Some(Box::new(Resource {
                codes: vec![ApiErrorCode::Model],
                name: "model 'weights'".into(),
                plural: "models",
                listed_by: Suggestion::of::<Greet>(&[]),
                within: None,
            })),
        }
    }

    fn project_exists() -> Result<(), ClientError> {
        Ok(())
    }

    fn no_such_project() -> Result<(), ClientError> {
        Err(ClientError::NotFound)
    }

    fn console_unreachable() -> Result<(), ClientError> {
        Err(ClientError::InternalServerError)
    }

    fn console_refuses() -> Result<(), ClientError> {
        Err(api_error(403, ApiErrorCode::Unknown))
    }

    fn not_looked_up() -> Result<(), ClientError> {
        panic!("the project was looked up")
    }

    fn message_of(error: &anyhow::Error) -> String {
        ErrorReport::new(error).message.to_string()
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

    #[rstest]
    #[case::refused(api_error(403, ApiErrorCode::Unknown))]
    #[case::server_error(ClientError::InternalServerError)]
    #[case::unauthenticated(ClientError::Unauthenticated)]
    fn given_an_answer_that_is_not_about_it_being_there_when_looking_for_it_then_the_answer_stays(
        #[case] answer: ClientError,
    ) {
        let found = none_when_not_found::<u32>(Err(answer));

        assert!(found.is_err());
    }

    #[test]
    fn given_an_answer_about_the_resource_when_naming_what_is_missing_then_it_is_the_resource() {
        let answer = ClientError::NotFoundWithCode(ApiErrorCode::Dataset);
        let subject = Subject::Resource(images());

        let error = name_what_is_missing(answer, &subject, &demo(), &context(&[]), not_looked_up);

        assert_eq!(classify(&error), ErrorKind::NotFound);
        assert!(message_of(&error).contains("dataset 'images'"), "{error:?}");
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
        let subject = Subject::Resource(images());

        let error = name_what_is_missing(answer, &subject, &demo(), &context(&[]), no_such_project);

        let report = ErrorReport::new(&error);
        assert!(
            report.message.contains("project alice/demo"),
            "{}",
            report.message
        );
        assert!(report.hint.unwrap().contains("tracel projects list"));
        assert_eq!(classify(&error), kind);
    }

    #[test]
    fn given_an_answer_that_names_the_project_when_naming_what_is_missing_then_it_is_the_project_without_looking_it_up()
     {
        let subject = Subject::Resource(images());
        let answer = ClientError::NotFoundWithCode(ApiErrorCode::Project);

        let error = name_what_is_missing(answer, &subject, &demo(), &context(&[]), || {
            panic!("the answer already names the project")
        });

        assert_eq!(classify(&error), ErrorKind::NotFound);
        assert!(
            message_of(&error).contains("project alice/demo"),
            "{error:?}"
        );
    }

    #[rstest]
    fn given_an_answer_that_nothing_is_there_when_naming_what_is_missing_then_it_is_the_resource_whether_or_not_the_project_can_be_looked_up(
        #[values(
            ClientError::NotFound,
            ClientError::NotFoundWithCode(ApiErrorCode::Unknown)
        )]
        answer: ClientError,
        #[values(project_exists, console_unreachable, console_refuses)] look_up: fn() -> Result<
            (),
            ClientError,
        >,
    ) {
        let subject = Subject::Resource(images());

        let error = name_what_is_missing(answer, &subject, &demo(), &context(&[]), look_up);

        assert_eq!(classify(&error), ErrorKind::NotFound);
        assert!(message_of(&error).contains("dataset 'images'"), "{error:?}");
    }

    #[rstest]
    fn given_an_answer_that_nothing_is_there_for_a_resource_within_another_when_naming_what_is_missing_then_it_is_the_resource_and_not_what_it_is_within(
        #[values(
            ClientError::NotFound,
            ClientError::NotFoundWithCode(ApiErrorCode::Unknown)
        )]
        answer: ClientError,
    ) {
        let subject = Subject::Resource(version_of_weights());

        let error = name_what_is_missing(answer, &subject, &demo(), &context(&[]), project_exists);

        let message = message_of(&error);
        assert_eq!(classify(&error), ErrorKind::NotFound);
        assert!(message.contains("version 7"), "{message}");
        assert!(message.contains("model 'weights'"), "{message}");
    }

    #[test]
    fn given_the_stored_files_are_missing_when_naming_what_is_missing_then_it_says_so_of_the_resource()
     {
        let answer = ClientError::NotFoundWithCode(ApiErrorCode::ObjectStorageFile);
        let subject = Subject::Resource(images());

        let error = name_what_is_missing(answer, &subject, &demo(), &context(&[]), not_looked_up);

        let message = message_of(&error);
        assert_eq!(classify(&error), ErrorKind::NotFound);
        assert!(message.contains("dataset 'images'"), "{message}");
        assert!(message.contains("storage"), "{message}");
    }

    #[rstest]
    #[case::project_found(project_exists)]
    #[case::console_unreachable(console_unreachable)]
    fn given_a_refusal_about_nothing_and_a_project_that_may_exist_when_naming_what_is_missing_then_the_answer_stays(
        #[case] look_up: fn() -> Result<(), ClientError>,
        #[values(
            Subject::Project,
            Subject::Resource(images()),
            Subject::PartOf(images())
        )]
        subject: Subject,
    ) {
        let answer = api_error(403, ApiErrorCode::Unknown);

        let error = name_what_is_missing(answer, &subject, &demo(), &context(&[]), look_up);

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
        let subject = Subject::Resource(images());

        let error = name_what_is_missing(answer, &subject, &demo(), &context(&[]), not_looked_up);

        assert!(error.is::<ClientError>(), "{error:?}");
    }

    #[test]
    fn given_a_request_about_something_of_a_resource_when_the_answer_has_its_code_then_it_is_the_resource()
     {
        let answer = ClientError::NotFoundWithCode(ApiErrorCode::Dataset);
        let subject = Subject::PartOf(images());

        let error = name_what_is_missing(answer, &subject, &demo(), &context(&[]), not_looked_up);

        assert_eq!(classify(&error), ErrorKind::NotFound);
        assert!(message_of(&error).contains("dataset 'images'"), "{error:?}");
    }

    #[rstest]
    fn given_a_request_about_something_of_a_resource_when_the_answer_is_a_plain_404_and_the_project_is_there_then_the_answer_stays(
        #[values(
            ClientError::NotFound,
            ClientError::NotFoundWithCode(ApiErrorCode::Unknown)
        )]
        answer: ClientError,
        #[values(project_exists, console_unreachable)] look_up: fn() -> Result<(), ClientError>,
    ) {
        let subject = Subject::PartOf(images());

        let error = name_what_is_missing(answer, &subject, &demo(), &context(&[]), look_up);

        assert!(error.is::<ClientError>(), "{error:?}");
    }

    #[test]
    fn given_a_request_about_something_of_a_resource_when_the_answer_is_a_plain_404_and_there_is_no_such_project_then_it_is_the_project()
     {
        let subject = Subject::PartOf(images());

        let error = name_what_is_missing(
            ClientError::NotFound,
            &subject,
            &demo(),
            &context(&[]),
            no_such_project,
        );

        assert!(
            message_of(&error).contains("project alice/demo"),
            "{error:?}"
        );
    }
}
