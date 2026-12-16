use super::get::GetDataset;
use super::list::ListDatasets;
use super::versions;
use crate::command::Group;

pub fn group() -> Group {
    Group::new("datasets", "Browse the project's datasets")
        .command::<ListDatasets>()
        .command::<GetDataset>()
        .group(versions::group())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use crate::error::{ErrorKind, classify};
    use crate::test_support::failure;

    #[rstest]
    #[case::list(&["datasets", "list", "--project", "alice/demo"])]
    #[case::a_page(&["datasets", "list", "--page", "1", "--limit", "10", "--project", "alice/demo"])]
    #[case::get(&["datasets", "get", "images", "--project", "alice/demo"])]
    #[case::versions(&["datasets", "versions", "list", "images", "--project", "alice/demo"])]
    fn given_no_login_when_running_a_datasets_command_then_it_is_not_authenticated(
        #[case] args: &[&str],
    ) {
        let error = failure(args);

        assert_eq!(classify(&error), ErrorKind::NotAuthenticated);
    }
}
