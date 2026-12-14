use super::download::DownloadArtifact;
use super::list::ListArtifacts;
use crate::command::Group;

pub fn group() -> Group {
    Group::new("artifacts", "Browse and download experiment artifacts")
        .command::<ListArtifacts>()
        .command::<DownloadArtifact>()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use crate::error::{ErrorKind, classify};
    use crate::test_support::failure;

    #[rstest]
    #[case::list(&["artifacts", "list", "3", "--project", "alice/demo"])]
    #[case::filtered_list(&["artifacts", "list", "3", "--name", "weights", "--project", "alice/demo"])]
    #[case::download(&["artifacts", "download", "3", "weights", "--project", "alice/demo"])]
    #[case::download_into_a_directory(&["artifacts", "download", "3", "weights", "--directory", "out", "--project", "alice/demo"])]
    fn given_no_login_when_running_an_artifacts_command_then_it_is_not_authenticated(
        #[case] args: &[&str],
    ) {
        let error = failure(args);

        assert_eq!(classify(&error), ErrorKind::NotAuthenticated);
    }

    #[test]
    fn given_a_file_as_the_directory_when_downloading_an_artifact_then_it_is_a_usage_error_before_a_login()
     {
        let parent = tempfile::tempdir().unwrap();
        let file = parent.path().join("weights");
        std::fs::write(&file, b"existing").unwrap();

        let error = failure(&[
            "artifacts",
            "download",
            "3",
            "weights",
            "--directory",
            file.to_str().unwrap(),
            "--project",
            "alice/demo",
        ]);

        assert_eq!(classify(&error), ErrorKind::Usage);
    }
}
