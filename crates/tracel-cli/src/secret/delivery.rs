use std::path::PathBuf;

use clap::Args;

use super::private_file::PrivateFile;
use super::staged::StagedSecret;
use crate::error::{CliError, ErrorKind};

/// Where a command that hands out a secret puts it, which the secret is never printed
/// without being asked for. A command flattens it into its arguments, calls
/// [`check`](Self::check) from its own `check`, and [`stage`](Self::stage)s the delivery before
/// it creates the secret.
#[derive(Args, Clone, Debug)]
pub struct SecretDelivery {
    /// Write the secret to a new file, readable only by you on Unix
    #[arg(long, value_name = "PATH")]
    secret_file: Option<PathBuf>,
    /// Print the secret
    #[arg(long)]
    show_secret: bool,
    /// Replace the secret file if it exists
    #[arg(long, requires = "secret_file")]
    force: bool,
}

impl SecretDelivery {
    /// Refuse a command that says neither where the secret goes nor to print it, before it
    /// creates anything.
    pub fn check(&self) -> Result<(), CliError> {
        if self.secret_file.is_none() && !self.show_secret {
            return Err(
                CliError::new(ErrorKind::Usage, "The secret needs somewhere to go.").with_hint(
                    "Pass --secret-file <path> to write it to a file only you can read, \
                     or --show-secret to print it.",
                ),
            );
        }
        Ok(())
    }

    /// Make ready the file the secret goes to, so that an existing file, or a place that
    /// can't hold one, fails the command before it creates the secret. Refuses what
    /// [`check`](Self::check) refuses.
    pub fn stage(self) -> Result<StagedSecret, CliError> {
        self.check()?;
        let file = self
            .secret_file
            .map(|path| PrivateFile::stage(path, self.force))
            .transpose()?;
        Ok(StagedSecret::new(file, self.show_secret))
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::{ErrorReport, classify};
    use crate::test_support::arguments;

    fn delivery(args: &[&str]) -> SecretDelivery {
        arguments(args)
    }

    fn kind_of(error: CliError) -> ErrorKind {
        classify(&anyhow::Error::new(error))
    }

    #[test]
    fn given_neither_a_file_nor_show_secret_when_checking_then_it_is_a_usage_error_that_names_both_flags()
     {
        let checked = delivery(&[]).check();

        let error = anyhow::Error::new(checked.unwrap_err());
        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::Usage);
        let hint = report.hint.unwrap();
        assert!(hint.contains("--secret-file"), "{hint}");
        assert!(hint.contains("--show-secret"), "{hint}");
    }

    #[rstest]
    #[case::a_file(&["--secret-file", "key.txt"])]
    #[case::show_secret(&["--show-secret"])]
    fn given_a_file_or_show_secret_when_checking_then_the_command_goes_on(#[case] args: &[&str]) {
        let checked = delivery(args).check();

        assert!(checked.is_ok());
    }

    #[test]
    fn given_neither_a_file_nor_show_secret_when_staging_then_the_secret_is_not_left_to_go_nowhere()
    {
        let staged = delivery(&[]).stage();

        assert_eq!(kind_of(staged.unwrap_err()), ErrorKind::Usage);
    }

    #[test]
    fn given_an_existing_file_when_staging_without_force_then_it_conflicts_and_the_file_stays() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("key.txt");
        std::fs::write(&path, "kept").unwrap();

        let staged = delivery(&["--secret-file", path.to_str().unwrap()]).stage();

        assert_eq!(kind_of(staged.unwrap_err()), ErrorKind::Conflict);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "kept");
    }

    #[test]
    fn given_an_existing_file_when_staging_with_force_then_delivering_replaces_it() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("key.txt");
        std::fs::write(&path, "replaced").unwrap();
        let args = ["--secret-file", path.to_str().unwrap(), "--force"];
        let staged = delivery(&args).stage().unwrap();

        staged.deliver("secret").unwrap();

        assert_eq!(std::fs::read_to_string(&path).unwrap().trim(), "secret");
    }

    #[rstest]
    #[case::a_folder_in_the_way(false)]
    #[case::a_folder_in_the_way_with_force(true)]
    fn given_a_folder_at_the_path_when_staging_then_it_is_refused_whatever_force_says(
        #[case] force: bool,
    ) {
        let folder = tempfile::tempdir().unwrap();
        let mut args = vec!["--secret-file", folder.path().to_str().unwrap()];
        if force {
            args.push("--force");
        }

        let staged = delivery(&args).stage();

        assert_eq!(kind_of(staged.unwrap_err()), ErrorKind::Usage);
    }

    fn staging_kind(path: &str) -> ErrorKind {
        kind_of(delivery(&["--secret-file", path]).stage().unwrap_err())
    }

    #[rstest]
    #[case::a_folder_that_does_not_exist("missing/key.txt")]
    #[case::a_name_that_ends_like_a_folder("key.txt/")]
    fn given_a_place_that_cannot_hold_the_file_when_staging_then_it_fails_before_the_secret_exists(
        #[case] relative: &str,
    ) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(relative);

        assert_eq!(staging_kind(path.to_str().unwrap()), ErrorKind::Usage);
    }

    #[test]
    fn given_a_name_the_system_cannot_hold_when_staging_then_it_fails_before_the_secret_exists() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("k".repeat(300));

        assert_eq!(staging_kind(path.to_str().unwrap()), ErrorKind::Usage);
    }

    #[test]
    fn given_a_staged_file_when_dropping_it_undelivered_then_the_folder_is_left_as_it_was() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("key.txt");
        let staged = delivery(&["--secret-file", path.to_str().unwrap()])
            .stage()
            .unwrap();

        drop(staged);

        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    }
}
