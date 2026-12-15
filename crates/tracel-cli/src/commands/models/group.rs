use super::alias;
use super::collections;
use super::get::GetModel;
use super::list::ListModels;
use super::move_models::MoveModels;
use super::promote::PromoteModel;
use super::pull::PullModel;
use super::push::PushModel;
use super::versions::ListModelVersions;
use crate::command::Group;

pub fn group() -> Group {
    Group::new("models", "Browse and manage models")
        .command::<ListModels>()
        .command::<GetModel>()
        .command::<ListModelVersions>()
        .command::<PullModel>()
        .command::<PushModel>()
        .command::<PromoteModel>()
        .command::<MoveModels>()
        .group(alias::group())
        .group(collections::group())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use crate::error::{ErrorKind, classify};
    use crate::test_support::failure;

    #[rstest]
    #[case::list(&["models", "list", "--project", "alice/demo"])]
    #[case::get(&["models", "get", "weights", "--project", "alice/demo"])]
    #[case::get_a_version(&["models", "get", "weights", "--version", "7", "--project", "alice/demo"])]
    #[case::versions(&["models", "versions", "weights", "--project", "alice/demo"])]
    #[case::all_versions(&["models", "versions", "weights", "--all", "--project", "alice/demo"])]
    #[case::pull(&["models", "pull", "weights", "--project", "alice/demo"])]
    #[case::push(&["models", "push", "weights", "--directory", "src", "--project", "alice/demo"])]
    #[case::promote(&["models", "promote", "weights", "--experiment", "1", "--artifact", "weights", "--project", "alice/demo"])]
    #[case::aliases(&["models", "alias", "list", "weights", "--project", "alice/demo"])]
    #[case::set_an_alias(&["models", "alias", "set", "weights", "production", "7", "--project", "alice/demo"])]
    fn given_no_login_when_running_a_models_command_then_it_is_not_authenticated(
        #[case] args: &[&str],
    ) {
        let error = failure(args);

        assert_eq!(classify(&error), ErrorKind::NotAuthenticated);
    }

    #[test]
    fn given_no_terminal_and_no_yes_when_removing_an_alias_then_it_asks_nothing_before_the_login() {
        let error = failure(&[
            "models",
            "alias",
            "remove",
            "weights",
            "production",
            "--project",
            "alice/demo",
        ]);

        assert_eq!(classify(&error), ErrorKind::NotAuthenticated);
    }
}
