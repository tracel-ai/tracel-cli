//! What a command says when the Tracel Console has no project by the name it was given.

use crate::command::Project;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::workspace::ProjectSource;

/// The hint to list the projects a user can pass with `--project`.
pub fn list_projects_hint(context: &CliContext) -> String {
    format!(
        "List your projects with `{}`.",
        context.console_command(&["project", "list"])
    )
}

/// Build the error for a project the Tracel Console doesn't have, with a hint that fits
/// how it was selected.
pub fn missing_project(project: &Project, context: &CliContext) -> CliError {
    let hint = match project.source {
        ProjectSource::TracelToml => format!(
            "Run `{}` to link another project.",
            context.command(&["init", "--force"])
        ),
        ProjectSource::Flag | ProjectSource::Env => list_projects_hint(context),
    };
    CliError::new(
        ErrorKind::NotFound,
        format!("No project {project} on the Tracel Console."),
    )
    .with_hint(hint)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::ErrorReport;
    use crate::test_support::context;

    #[rstest]
    #[case::flag(
        ProjectSource::Flag,
        &["--project", "alice/demo", "--staging", "2"],
        "`tracel project list --staging 2`"
    )]
    #[case::env(ProjectSource::Env, &["--staging", "2"], "`tracel project list --staging 2`")]
    #[case::tracel_toml(
        ProjectSource::TracelToml,
        &["-C", "training", "--staging", "2"],
        "`tracel init --force -C training --staging 2`"
    )]
    fn given_how_a_project_was_selected_when_the_console_lacks_it_then_the_hint_suggests_the_fitting_command(
        #[case] source: ProjectSource,
        #[case] flags: &[&str],
        #[case] command: &str,
    ) {
        let project = Project {
            namespace: "alice".into(),
            name: "demo".into(),
            source,
        };

        let error = anyhow::Error::new(missing_project(&project, &context(flags)));

        let hint = ErrorReport::new(&error).hint.unwrap();
        assert!(hint.contains(command), "{hint}");
    }
}
