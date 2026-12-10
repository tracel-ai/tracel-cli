use super::cancel::CancelJob;
use super::get::GetJob;
use super::list::ListJobs;
use super::logs::ShowJobLogs;
use super::wait::WaitForJob;
use crate::command::Group;

pub fn group() -> Group {
    Group::new("jobs", "Browse, follow and cancel jobs")
        .command::<ListJobs>()
        .command::<GetJob>()
        .command::<ShowJobLogs>()
        .command::<CancelJob>()
        .command::<WaitForJob>()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use crate::error::{ErrorKind, classify};
    use crate::test_support::failure;

    #[rstest]
    #[case::list(&["jobs", "list", "--project", "alice/demo"])]
    #[case::get(&["jobs", "get", "3", "--project", "alice/demo"])]
    #[case::logs(&["jobs", "logs", "3", "--project", "alice/demo"])]
    #[case::followed_logs(&["jobs", "logs", "3", "--follow", "--project", "alice/demo"])]
    #[case::confirmed_cancel(&["jobs", "cancel", "3", "--yes", "--project", "alice/demo"])]
    #[case::wait(&["jobs", "wait", "3", "--project", "alice/demo"])]
    fn given_no_login_when_running_a_jobs_command_then_it_is_not_authenticated(
        #[case] args: &[&str],
    ) {
        let error = failure(args);

        assert_eq!(classify(&error), ErrorKind::NotAuthenticated);
    }
}
