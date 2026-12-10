use std::mem::discriminant;

use tracel_client::{ApiErrorCode, ClientError};

use crate::command::Project;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};

/// Something a project holds on the Tracel Console, with what an error says when it is
/// missing.
pub struct Resource {
    /// The Tracel Console's code for a missing one.
    pub code: ApiErrorCode,
    /// How a sentence names it, such as "dataset 'images'".
    pub name: String,
    /// What several are called, such as "datasets".
    pub plural: &'static str,
    /// The arguments of the `tracel` command that lists them.
    pub listed_by: &'static [&'static str],
}

impl Resource {
    /// Whether `error` is the Tracel Console saying that it doesn't have this.
    pub fn is_missing(&self, error: &ClientError) -> bool {
        matches!(error, ClientError::NotFoundWithCode(code)
            if discriminant(code) == discriminant(&self.code))
    }

    /// Build the error for a `project` that doesn't have this.
    pub fn missing_from(&self, project: &Project, context: &CliContext) -> CliError {
        let list = context.command(self.listed_by);
        CliError::new(
            ErrorKind::NotFound,
            format!("No {} in {project}.", self.name),
        )
        .with_hint(format!("List {} with `{list}`.", self.plural))
    }
}
