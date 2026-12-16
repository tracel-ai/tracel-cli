use super::create::CreateProject;
use super::get::GetProject;
use super::list::ListProjects;
use crate::command::Group;

pub fn group() -> Group {
    Group::new("projects", "Show, list and create projects")
        .command::<GetProject>()
        .command::<ListProjects>()
        .command::<CreateProject>()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use crate::error::{ErrorKind, classify};
    use crate::test_support::failure;

    #[rstest]
    #[case::create(&["projects", "create", "alice/demo"])]
    #[case::list(&["projects", "list"])]
    #[case::list_of_a_namespace(&["projects", "list", "alice"])]
    #[case::get(&["projects", "get", "--project", "alice/demo"])]
    fn given_no_login_when_running_a_projects_command_then_it_is_not_authenticated(
        #[case] args: &[&str],
    ) {
        let error = failure(args);

        assert_eq!(classify(&error), ErrorKind::NotAuthenticated);
    }
}
