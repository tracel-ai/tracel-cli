use super::create::CreateCollection;
use super::delete::DeleteCollection;
use super::get::GetCollection;
use super::list::ListCollections;
use super::update::UpdateCollection;
use crate::command::Group;

pub fn group() -> Group {
    Group::new("collections", "Browse and manage model collections")
        .command::<ListCollections>()
        .command::<GetCollection>()
        .command::<CreateCollection>()
        .command::<UpdateCollection>()
        .command::<DeleteCollection>()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use crate::error::{ErrorKind, ErrorReport, classify};
    use crate::test_support::failure;

    #[rstest]
    #[case::list(&["models", "collections", "list", "--project", "alice/demo"])]
    #[case::get(&["models", "collections", "get", "qwen", "--project", "alice/demo"])]
    #[case::create(&["models", "collections", "create", "Qwen", "--project", "alice/demo"])]
    #[case::confirmed_delete(&["models", "collections", "delete", "qwen", "--yes", "--project", "alice/demo"])]
    #[case::update(&["models", "collections", "update", "qwen", "--name", "Qwen 3", "--project", "alice/demo"])]
    #[case::list_a_collections_models(&["models", "list", "--collection", "qwen", "--project", "alice/demo"])]
    #[case::move_into_a_collection(&["models", "move", "weights", "qwen", "--project", "alice/demo"])]
    #[case::move_out_of_a_collection(&["models", "move", "weights", "--out", "--project", "alice/demo"])]
    #[case::push_into_a_collection(&["models", "push", "weights", "-d", "src", "--collection", "qwen", "--project", "alice/demo"])]
    #[case::promote_into_a_collection(&["models", "promote", "weights", "--experiment", "1", "--artifact", "weights", "--collection", "qwen", "--project", "alice/demo"])]
    fn given_no_login_when_running_a_command_that_files_or_lists_collections_then_it_is_not_authenticated(
        #[case] args: &[&str],
    ) {
        let error = failure(args);

        assert_eq!(classify(&error), ErrorKind::NotAuthenticated);
    }

    #[test]
    fn given_no_terminal_and_no_yes_when_deleting_a_collection_then_it_needs_yes_before_a_login() {
        let error = failure(&[
            "models",
            "collections",
            "delete",
            "qwen",
            "--project",
            "alice/demo",
        ]);

        assert_eq!(classify(&error), ErrorKind::ConfirmationRequired);
        assert!(ErrorReport::new(&error).hint.unwrap().contains("--yes"));
    }
}
