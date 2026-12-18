use super::logs::ShowLogs;
use super::status::ShowStatus;
use super::{benches, keys, nodes, programs, tunings};
use crate::command::Group;

pub fn group() -> Group {
    Group::new(
        "metabolic",
        "Operate the project's Metabolic cluster on the Tracel Console",
    )
    .command::<ShowStatus>()
    .group(nodes::group())
    .group(programs::group())
    .group(keys::group())
    .group(benches::group())
    .command::<ShowLogs>()
    .group(tunings::group())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use crate::error::{ErrorKind, classify};
    use crate::test_support::failure;

    #[rstest]
    #[case::status(&["metabolic", "status", "--project", "acme/chat"])]
    #[case::nodes_list(&["metabolic", "nodes", "list", "--project", "acme/chat"])]
    #[case::nodes_get(&["metabolic", "nodes", "get", "gpu-1", "--project", "acme/chat"])]
    #[case::programs_list(&["metabolic", "programs", "list", "--project", "acme/chat"])]
    #[case::programs_get(&["metabolic", "programs", "get", "support", "--project", "acme/chat"])]
    #[case::nodes_add(&["metabolic", "nodes", "add", "gpu-1", "--project", "acme/chat", "--show-secret"])]
    #[case::nodes_wait(&["metabolic", "nodes", "wait", "gpu-1", "--project", "acme/chat"])]
    #[case::nodes_upgrade(&["metabolic", "nodes", "upgrade", "gpu-1", "--project", "acme/chat"])]
    #[case::nodes_revoke(&["metabolic", "nodes", "revoke", "gpu-1", "--project", "acme/chat", "--yes"])]
    #[case::nodes_rename(&["metabolic", "nodes", "rename", "gpu-1", "gpu-2", "--project", "acme/chat"])]
    #[case::keys_list(&["metabolic", "keys", "list", "--project", "acme/chat"])]
    #[case::benches_list(&["metabolic", "benches", "list", "--project", "acme/chat"])]
    #[case::benches_get(&["metabolic", "benches", "get", "3fdc6027-7740-4b82-9e80-b39caf8b3aaa", "--project", "acme/chat"])]
    #[case::benches_create(&["metabolic", "benches", "create", "gpu-1", "--project", "acme/chat", "--yes"])]
    #[case::benches_wait(&["metabolic", "benches", "wait", "3fdc6027-7740-4b82-9e80-b39caf8b3aaa", "--project", "acme/chat"])]
    #[case::benches_compare(&["metabolic", "benches", "compare", "gpu-1", "--project", "acme/chat"])]
    #[case::logs(&["metabolic", "logs", "--project", "acme/chat"])]
    #[case::logs_of_a_range(&["metabolic", "logs", "--from", "2026-12-10T10:00:00Z", "--to", "2026-12-10T11:00:00Z", "--node", "gpu-1", "--project", "acme/chat"])]
    #[case::tunings_list(&["metabolic", "tunings", "list", "--project", "acme/chat"])]
    #[case::tunings_pull(&["metabolic", "tunings", "pull", "3fdc6027-7740-4b82-9e80-b39caf8b3aaa", "--project", "acme/chat"])]
    #[case::tunings_delete(&["metabolic", "tunings", "delete", "3fdc6027-7740-4b82-9e80-b39caf8b3aaa", "--project", "acme/chat", "--yes"])]
    fn given_no_login_when_running_a_metabolic_command_then_it_is_not_authenticated(
        #[case] args: &[&str],
    ) {
        let error = failure(args);

        assert_eq!(classify(&error), ErrorKind::NotAuthenticated);
    }
}
