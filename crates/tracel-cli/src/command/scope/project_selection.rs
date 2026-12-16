use super::project::no_project;
use super::{NoFlags, Project, Scope, ScopeFlags};
use crate::workspace::{ProjectSource, ResolvedProject, TracelProject, resolve_project};

/// What selects the project, for a command that asks for it when it needs it. A command that
/// can do without a project doesn't fail on a `tracel.toml` it never reads, and one that
/// checks more first fails on that before it looks for the project.
pub struct ProjectSelection {
    flag: Option<TracelProject>,
    /// The command that links the folder to a project, for the hint when none is selected.
    link: String,
}

impl ProjectSelection {
    /// The selected project. Fails as `Project` does when none is selected or what selects it
    /// can't be read.
    pub fn required(&self) -> anyhow::Result<Project> {
        Ok(self.optional()?.ok_or_else(|| no_project(&self.link))?)
    }

    /// The selected project, `None` when nothing selects one. Fails when what selects it
    /// can't be read.
    pub fn optional(&self) -> anyhow::Result<Option<Project>> {
        Ok(resolve_project(self.flag.as_ref())?.map(Project::from))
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
        Self {
            flag,
            link: String::new(),
        }
    }
}

impl Scope for ProjectSelection {
    type Flags = NoFlags;

    fn resolve(global: &ScopeFlags<'_>, _: NoFlags) -> anyhow::Result<Self> {
        Ok(Self {
            flag: global.project.cloned(),
            link: global.link.to_string(),
        })
    }

    fn project(&self) -> Option<String> {
        let project = self.optional().ok().flatten();
        project.map(|project| project.to_string())
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::workspace::parse_project;

    fn selection(flag: Option<&str>) -> ProjectSelection {
        ProjectSelection::flagged(flag.map(|flag| parse_project(flag).unwrap()))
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
