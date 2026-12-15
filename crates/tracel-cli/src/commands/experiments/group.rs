use super::compare::CompareExperiments;
use super::get::GetExperiment;
use super::list::ListExperiments;
use super::logs::ShowExperimentLogs;
use super::metrics::ShowExperimentMetrics;
use crate::command::Group;

pub fn group() -> Group {
    Group::new(
        "experiments",
        "Browse and compare experiments, their metrics and logs",
    )
    .alias("exp")
    .command::<ListExperiments>()
    .command::<GetExperiment>()
    .command::<ShowExperimentMetrics>()
    .command::<ShowExperimentLogs>()
    .command::<CompareExperiments>()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use crate::error::{ErrorKind, classify};
    use crate::test_support::failure;

    #[rstest]
    #[case::list(&["experiments", "list", "--project", "alice/demo"])]
    #[case::get(&["experiments", "get", "3", "--project", "alice/demo"])]
    #[case::latest(&["experiments", "get", "latest", "--project", "alice/demo"])]
    #[case::metrics(&["experiments", "metrics", "3", "--project", "alice/demo"])]
    #[case::logs(&["experiments", "logs", "3", "--project", "alice/demo"])]
    #[case::followed_logs(&["experiments", "logs", "3", "--follow", "--project", "alice/demo"])]
    #[case::compare(&["experiments", "compare", "3", "4", "--project", "alice/demo"])]
    #[case::by_its_short_name(&["exp", "list", "--project", "alice/demo"])]
    fn given_no_login_when_running_an_experiments_command_then_it_is_not_authenticated(
        #[case] args: &[&str],
    ) {
        let error = failure(args);

        assert_eq!(classify(&error), ErrorKind::NotAuthenticated);
    }

    #[test]
    fn given_the_same_experiment_twice_when_comparing_then_it_is_a_usage_error_before_a_login() {
        let error = failure(&[
            "experiments",
            "compare",
            "3",
            "3",
            "--project",
            "alice/demo",
        ]);

        assert_eq!(classify(&error), ErrorKind::Usage);
    }
}
