use super::status::ShowStatus;
use super::{nodes, programs};
use crate::command::Group;

pub fn group() -> Group {
    Group::new(
        "metabolic",
        "Operate the project's Metabolic cluster on the Tracel Console",
    )
    .command::<ShowStatus>()
    .group(nodes::group())
    .group(programs::group())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use crate::error::{ErrorKind, classify};
    use crate::test_support::failure;

    #[rstest]
    #[case::status(&["metabolic", "status", "--project", "acme/chat"])]
    #[case::nodes(&["metabolic", "nodes", "list", "--project", "acme/chat"])]
    #[case::node(&["metabolic", "nodes", "get", "gpu-1", "--project", "acme/chat"])]
    #[case::programs(&["metabolic", "programs", "list", "--project", "acme/chat"])]
    #[case::program(&["metabolic", "programs", "get", "support", "--project", "acme/chat"])]
    fn given_no_login_when_running_a_metabolic_command_then_it_is_not_authenticated(
        #[case] args: &[&str],
    ) {
        let error = failure(args);

        assert_eq!(classify(&error), ErrorKind::NotAuthenticated);
    }
}
