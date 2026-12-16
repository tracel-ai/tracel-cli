use serde::Serialize;
use tracel_client::console::auth::DeviceFlowError;
use tracel_client::{ApiErrorCode, ClientError};

use crate::console::ConnectError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorKind {
    Internal,
    Usage,
    NotAuthenticated,
    Forbidden,
    NotFound,
    Conflict,
    ConfirmationRequired,
    LimitReached,
    JobFailed,
    Timeout,
    Unavailable,
    UpdateRequired,
    /// A release whose archive or signature is not the one it announces.
    UntrustedRelease,
    /// Stopped by a signal, which a shell reports as exit code 130.
    Interrupted,
}

impl ErrorKind {
    pub const fn exit_code(self) -> i32 {
        match self {
            Self::Internal => 1,
            Self::Usage => 2,
            Self::NotAuthenticated => 3,
            Self::Forbidden => 4,
            Self::NotFound => 5,
            Self::Conflict => 6,
            Self::ConfirmationRequired => 7,
            Self::LimitReached => 8,
            Self::JobFailed => 9,
            Self::Timeout => 10,
            Self::Unavailable => 11,
            Self::UpdateRequired => 12,
            Self::UntrustedRelease => 13,
            Self::Interrupted => 130,
        }
    }

    /// The hint an error of this kind carries when it names none.
    pub const fn default_hint(self) -> Option<&'static str> {
        match self {
            Self::UpdateRequired => Some("Run `tracel update`."),
            Self::UntrustedRelease => {
                Some("Nothing was changed. Try again later, and tell Tracel if it keeps happening.")
            }
            _ => None,
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct CliError {
    pub kind: ErrorKind,
    message: String,
    hint: Option<String>,
}

impl CliError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            hint: None,
        }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Add `hint` after the hint it has, or make it the hint when it has none.
    pub fn with_more_hint(mut self, hint: impl Into<String>) -> Self {
        let hint = hint.into();
        self.hint = Some(match self.hint {
            Some(own) => format!("{own} {hint}"),
            None => hint,
        });
        self
    }
}

#[derive(Serialize)]
pub struct ErrorReport<'a> {
    code: ErrorKind,
    pub message: String,
    pub hint: Option<&'a str>,
    pub exit_code: i32,
}

impl<'a> ErrorReport<'a> {
    pub fn new(error: &'a anyhow::Error) -> Self {
        let code = classify(error);
        let hint = explicit_error(error)
            .and_then(|error| error.hint.as_deref())
            .or(code.default_hint());
        Self {
            code,
            message: sentence(format!("{error:#}")),
            hint,
            exit_code: code.exit_code(),
        }
    }
}

/// End `text` with a period unless it already ends a sentence. An error chain such as
/// "Can't read 'a': No such file or directory (os error 2)" ends without one.
fn sentence(text: String) -> String {
    let text = text.trim_end();
    if text.ends_with(['.', '!', '?']) {
        text.to_string()
    } else {
        format!("{text}.")
    }
}

pub fn classify(error: &anyhow::Error) -> ErrorKind {
    if let Some(error) = explicit_error(error) {
        return error.kind;
    }

    for cause in error.chain() {
        if let Some(error) = cause.downcast_ref::<ConnectError>() {
            return match error {
                ConnectError::NoCredentials
                | ConnectError::InvalidCredentials
                | ConnectError::ApiKeyRefused => ErrorKind::NotAuthenticated,
                ConnectError::ServerConnectionError(_) => ErrorKind::Unavailable,
                ConnectError::SessionStore(error) | ConnectError::VersionRefused(error) => {
                    classify_client(error)
                }
            };
        }
        if let Some(error) = cause.downcast_ref::<ClientError>() {
            return classify_client(error);
        }
        if let Some(error) = cause.downcast_ref::<DeviceFlowError>() {
            return match error {
                DeviceFlowError::Client(error) => classify_client(error),
                _ => ErrorKind::NotAuthenticated,
            };
        }
    }
    ErrorKind::Internal
}

fn explicit_error(error: &anyhow::Error) -> Option<&CliError> {
    error.downcast_ref::<CliError>().or_else(|| {
        error
            .chain()
            .find_map(|cause| cause.downcast_ref::<CliError>())
    })
}

/// What the HTTP status the Tracel Console refuses a request with means to the user.
pub fn kind_of_status(status: u16) -> ErrorKind {
    match status {
        400 | 422 => ErrorKind::Usage,
        401 => ErrorKind::NotAuthenticated,
        403 => ErrorKind::Forbidden,
        404 => ErrorKind::NotFound,
        409 => ErrorKind::Conflict,
        429 | 500..=599 => ErrorKind::Unavailable,
        _ => ErrorKind::Internal,
    }
}

fn classify_client(error: &ClientError) -> ErrorKind {
    match error {
        ClientError::Unauthenticated | ClientError::AppSessionEnded => ErrorKind::NotAuthenticated,
        ClientError::CredentialNotAllowed | ClientError::ApiKeyOutsideItsNamespace(_) => {
            ErrorKind::Forbidden
        }
        ClientError::NotFound | ClientError::NotFoundWithCode(_) => ErrorKind::NotFound,
        ClientError::InternalServerError => ErrorKind::Unavailable,
        ClientError::ApiError { body, .. } if matches!(body.code, ApiErrorCode::LimitReached) => {
            ErrorKind::LimitReached
        }
        ClientError::ApiError { body, .. }
            if matches!(body.code, ApiErrorCode::UnsupportedSdkVersion) =>
        {
            ErrorKind::UpdateRequired
        }
        ClientError::ApiError { status, .. } => kind_of_status(status.as_u16()),
        // A request that never got a response, such as a refused connection.
        ClientError::UnknownError(_) => ErrorKind::Unavailable,
        _ => ErrorKind::Internal,
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::test_support::api_error;

    fn refusal() -> ClientError {
        api_error(412, ApiErrorCode::UnsupportedSdkVersion)
    }

    #[test]
    fn given_a_client_error_under_context_when_classifying_then_the_client_error_decides() {
        let error = anyhow::Error::new(ClientError::NotFound).context("Can't read model 'weights'");

        assert_eq!(classify(&error), ErrorKind::NotFound);
    }

    #[test]
    fn given_a_cli_error_under_context_when_reporting_then_its_kind_and_hint_are_kept() {
        let error = anyhow::Error::new(ClientError::NotFound)
            .context(CliError::new(ErrorKind::LimitReached, "Limit reached.").with_hint("Wait."))
            .context("Can't upload");

        let report = ErrorReport::new(&error);

        assert_eq!(report.code, ErrorKind::LimitReached);
        assert_eq!(report.hint, Some("Wait."));
    }

    #[rstest]
    #[case::after_its_hint(Some("List models."), "List models. Leave out --out.")]
    #[case::as_its_hint(None, "Leave out --out.")]
    fn given_an_error_when_saying_more_then_it_follows_the_hint_it_has(
        #[case] own: Option<&str>,
        #[case] expected: &str,
    ) {
        let error = CliError::new(ErrorKind::NotFound, "No model.");
        let error = match own {
            Some(hint) => error.with_hint(hint),
            None => error,
        };

        let said = error.with_more_hint("Leave out --out.");

        assert_eq!(said.hint.as_deref(), Some(expected));
    }

    #[test]
    fn given_an_error_when_saying_more_then_its_kind_and_message_are_kept() {
        let error = CliError::new(ErrorKind::NotFound, "No model.");

        let said = error.with_more_hint("Leave out --out.");

        assert_eq!(said.kind, ErrorKind::NotFound);
        assert_eq!(said.to_string(), "No model.");
    }

    #[test]
    fn given_an_api_key_used_outside_its_namespace_when_reporting_then_it_is_forbidden() {
        let message = "This API key belongs to the `test` namespace and cannot reach `tracel-ai`: use a key created in `tracel-ai`";
        let error = anyhow::Error::new(ClientError::ApiKeyOutsideItsNamespace(message.into()));

        let report = ErrorReport::new(&error);

        assert_eq!(report.code, ErrorKind::Forbidden);
        assert_eq!(report.message, format!("{message}."));
    }

    #[test]
    fn given_a_limit_reached_error_with_a_forbidden_status_when_classifying_then_the_limit_decides()
    {
        let error = anyhow::Error::new(api_error(403, ApiErrorCode::LimitReached));

        assert_eq!(classify(&error), ErrorKind::LimitReached);
    }

    #[rstest]
    #[case::bad_request(400, ErrorKind::Usage)]
    #[case::no_login(401, ErrorKind::NotAuthenticated)]
    #[case::no_right(403, ErrorKind::Forbidden)]
    #[case::unknown(404, ErrorKind::NotFound)]
    #[case::taken(409, ErrorKind::Conflict)]
    #[case::busy(429, ErrorKind::Unavailable)]
    #[case::down(503, ErrorKind::Unavailable)]
    #[case::unexpected(418, ErrorKind::Internal)]
    fn given_a_status_the_console_refuses_with_when_reading_it_then_it_means_what_the_user_can_do(
        #[case] status: u16,
        #[case] kind: ErrorKind,
    ) {
        assert_eq!(kind_of_status(status), kind);
    }

    #[rstest]
    #[case::no_response(ClientError::UnknownError("connection refused".into()))]
    #[case::server_error(ClientError::InternalServerError)]
    #[case::too_many_requests(api_error(429, ApiErrorCode::Unknown))]
    fn given_a_console_that_cannot_answer_when_classifying_then_it_is_unavailable(
        #[case] client_error: ClientError,
    ) {
        let error = anyhow::Error::new(client_error);

        assert_eq!(classify(&error), ErrorKind::Unavailable);
    }

    #[rstest]
    #[case::on_a_request(anyhow::Error::new(refusal()))]
    #[case::on_connecting(anyhow::Error::new(ConnectError::VersionRefused(refusal())))]
    fn given_a_console_that_refuses_the_cli_version_when_classifying_then_an_update_is_required(
        #[case] error: anyhow::Error,
    ) {
        assert_eq!(classify(&error), ErrorKind::UpdateRequired);
    }

    #[test]
    fn given_a_console_that_refuses_the_cli_version_when_reporting_then_the_hint_runs_the_update() {
        let error = anyhow::Error::new(refusal());

        let report = ErrorReport::new(&error);

        assert_eq!(report.hint, Some("Run `tracel update`."));
    }

    #[test]
    fn given_a_login_that_failed_on_a_client_error_when_classifying_then_the_client_error_decides()
    {
        let error = anyhow::Error::new(DeviceFlowError::Client(ClientError::InternalServerError));

        assert_eq!(classify(&error), ErrorKind::Unavailable);
    }

    #[test]
    fn given_an_error_nothing_classifies_when_classifying_then_it_is_internal() {
        let error = anyhow::anyhow!("unexpected");

        assert_eq!(classify(&error), ErrorKind::Internal);
    }

    #[rstest]
    #[case::sentence(anyhow::anyhow!("No model 'w'."), "No model 'w'.")]
    #[case::question(anyhow::anyhow!("Ready?"), "Ready?")]
    #[case::chain(
        anyhow::anyhow!("No such file").context("Can't read 'a'"),
        "Can't read 'a': No such file."
    )]
    #[case::trailing_space(anyhow::anyhow!("Can't read 'a'  "), "Can't read 'a'.")]
    fn given_an_error_when_reporting_it_then_its_message_ends_as_a_sentence(
        #[case] error: anyhow::Error,
        #[case] message: &str,
    ) {
        let report = ErrorReport::new(&error);

        assert_eq!(report.message, message);
    }
}
