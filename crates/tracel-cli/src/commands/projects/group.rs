use super::create::CreateProject;
use super::list::ListProjects;
use super::show::ShowProject;
use crate::command::Group;

pub fn group() -> Group {
    Group::new("projects", "Create projects on the Tracel Console").command::<CreateProject>()
}

/// The group that `projects` replaces: scripts still call it until the breaking release.
pub fn project_group() -> Group {
    Group::new("project", "Show the current project, or list projects")
        .bare::<ShowProject>()
        .command::<ListProjects>()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use crate::error::{ErrorKind, classify};
    use crate::test_support::failure;

    #[rstest]
    #[case::create(&["projects", "create", "alice/demo"])]
    #[case::list(&["project", "list"])]
    #[case::list_of_a_namespace(&["project", "list", "alice"])]
    #[case::show(&["project", "--project", "alice/demo"])]
    fn given_no_login_when_running_a_projects_command_then_it_is_not_authenticated(
        #[case] args: &[&str],
    ) {
        let error = failure(args);

        assert_eq!(classify(&error), ErrorKind::NotAuthenticated);
    }
}
