use super::{NoFlags, Project, Scope, ScopeFlags};
use crate::error::{ErrorKind, classify};
use crate::helpers::ProjectSource;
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
    pub fn named_by_flag(&self) -> Option<Project> {
        self.flag.as_ref().map(|flag| Project {
            namespace: flag.namespace.clone(),
            name: flag.name.clone(),
            source: ProjectSource::Flag,
        })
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
        ProjectSelection {
            flag: flag.map(|flag| parse_project(flag).unwrap()),
        }
    }

    fn alice_demo() -> Project {
        Project {
            namespace: "alice".into(),
            name: "demo".into(),
            source: ProjectSource::Flag,
        }
    }

    #[test]
    fn given_a_selected_project_when_asking_for_it_if_there_is_one_then_it_is_the_project() {
        let project = none_when_not_selected(Ok(alice_demo())).unwrap();

        assert_eq!(
            project.map(|project| project.to_string()).as_deref(),
            Some("alice/demo")
        );
    }

    #[test]
    fn given_no_selected_project_when_asking_for_it_if_there_is_one_then_there_is_none() {
        let not_found = CliError::new(ErrorKind::NotFound, "No project here.").into();

        let project = none_when_not_selected(Err(not_found)).unwrap();

        assert!(project.is_none());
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
        let project = selection(flag).named_by_flag();

        assert_eq!(project.map(|project| project.to_string()).as_deref(), named);
    }

    #[test]
    fn given_a_project_flag_when_naming_the_header_then_it_is_the_project() {
        let header = selection(Some("alice/demo")).project();

        assert_eq!(header.as_deref(), Some("alice/demo"));
    }
}
