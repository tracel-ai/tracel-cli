use super::{NoFlags, Project, Scope, ScopeFlags};
use crate::error::{ErrorKind, classify};
use crate::helpers::{ProjectSource, ResolvedProject};
use crate::tools::tracel_config::TracelProject;

/// What selects the project, for a command that asks for it when it needs it. A command that
/// can do without a project doesn't fail on a `tracel.toml` it never reads, and one that
/// checks more first fails on that before it looks for the project.
pub struct ProjectSelection {
    flag: Option<TracelProject>,
}

impl ProjectSelection {
    /// The selected project. Fails as `Project` does when none is selected or what selects it
    /// can't be read.
    pub fn required(&self) -> anyhow::Result<Project> {
        Project::resolve(
            &ScopeFlags {
                project: self.flag.as_ref(),
            },
            NoFlags,
        )
    }

    /// The selected project, `None` when nothing selects one. Fails when what selects it
    /// can't be read.
    pub fn optional(&self) -> anyhow::Result<Option<Project>> {
        none_when_not_selected(self.required())
    }

    /// The project `--project` names, whatever else selects one.
    pub fn to_flag_project(&self) -> Option<Project> {
        self.flag.clone().map(|project| {
            ResolvedProject {
                project,
                source: ProjectSource::Flag,
            }
            .into()
        })
    }
}

#[cfg(test)]
impl ProjectSelection {
    /// The selection `--project` makes, or none made by a flag when it isn't given.
    pub fn flagged(flag: Option<TracelProject>) -> Self {
        Self { flag }
    }
}

impl Scope for ProjectSelection {
    type Flags = NoFlags;

    fn resolve(global: &ScopeFlags<'_>, _: NoFlags) -> anyhow::Result<Self> {
        Ok(Self {
            flag: global.project.cloned(),
        })
    }

    fn project(&self) -> Option<String> {
        self.required().ok().map(|project| project.to_string())
    }
}

/// `None` for a project that nothing selects, the only way a project is not found.
fn none_when_not_selected(project: anyhow::Result<Project>) -> anyhow::Result<Option<Project>> {
    match project {
        Ok(project) => Ok(Some(project)),
        Err(error) if classify(&error) == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::CliError;
    use crate::helpers::parse_project;

    fn selection(flag: Option<&str>) -> ProjectSelection {
        ProjectSelection::flagged(flag.map(|flag| parse_project(flag).unwrap()))
    }

    fn alice_demo() -> Project {
        Project {
            namespace: "alice".into(),
            name: "demo".into(),
            source: ProjectSource::Flag,
        }
    }

    #[rstest]
    #[case::selected(Ok(alice_demo()), Some("alice/demo"))]
    #[case::not_found(
        Err(CliError::new(ErrorKind::NotFound, "No project here.").into()),
        None
    )]
    fn given_a_project_that_may_not_be_selected_when_asking_for_it_if_there_is_one_then_only_a_project_not_found_is_none(
        #[case] project: anyhow::Result<Project>,
        #[case] selected: Option<&str>,
    ) {
        let project = none_when_not_selected(project).unwrap();

        assert_eq!(
            project.map(|project| project.to_string()).as_deref(),
            selected
        );
    }

    #[rstest]
    #[case::unreadable_tracel_toml(ErrorKind::Usage)]
    #[case::anything_else(ErrorKind::Internal)]
    fn given_a_project_that_cannot_be_read_when_asking_for_it_if_there_is_one_then_it_fails(
        #[case] kind: ErrorKind,
    ) {
        let unreadable = CliError::new(kind, "Can't read tracel.toml.").into();

        let error = none_when_not_selected(Err(unreadable)).err().unwrap();

        assert_eq!(classify(&error), kind);
    }

    #[rstest]
    #[case::named(Some("alice/demo"), Some("alice/demo"))]
    #[case::not_named(None, None)]
    fn given_a_project_flag_when_asking_for_the_project_it_names_then_only_the_flag_answers(
        #[case] flag: Option<&str>,
        #[case] named: Option<&str>,
    ) {
        let project = selection(flag).to_flag_project();

        assert_eq!(project.map(|project| project.to_string()).as_deref(), named);
    }
}
