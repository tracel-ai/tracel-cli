use std::fmt;
use std::path::PathBuf;

use clap::Args;
use serde::Serialize;

use super::private_file::PrivateFile;
use crate::error::{CliError, ErrorKind};

/// Where a command that hands out a secret puts it, which the secret is never printed
/// without being asked for. A command flattens it into its arguments, calls
/// [`check`](Self::check) from its own `check`, and [`stage`](Self::stage)s the delivery before
/// it creates the secret.
#[derive(Args, Clone, Debug)]
pub struct SecretDelivery {
    /// Write the secret to a new file that only you can read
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
        match (&self.secret_file, self.show_secret) {
            (None, false) => {
                Err(
                    CliError::new(ErrorKind::Usage, "The secret needs somewhere to go.").with_hint(
                        "Pass --secret-file <path> to write it to a file only you can read, \
                 or --show-secret to print it.",
                    ),
                )
            }
            _ => Ok(()),
        }
    }

    /// Make ready the file the secret goes to, so that an existing file, or a place that
    /// can't hold one, fails the command before it creates the secret.
    pub fn stage(self) -> Result<StagedSecret, CliError> {
        let file = self
            .secret_file
            .map(|path| PrivateFile::stage(path, self.force))
            .transpose()?;
        Ok(StagedSecret {
            file,
            show: self.show_secret,
        })
    }
}

/// A delivery made ready, waiting for the secret.
#[derive(Debug)]
pub struct StagedSecret {
    file: Option<PrivateFile>,
    show: bool,
}

impl StagedSecret {
    /// Put `secret` where the user asked: in the file, and in the result when they asked
    /// to see it. Fails when the file can't be written, which is after the secret exists.
    pub fn deliver(self, secret: &str) -> std::io::Result<DeliveredSecret> {
        let secret_file = self
            .file
            .map(|file| file.write(&format!("{secret}\n")))
            .transpose()?;
        Ok(DeliveredSecret {
            secret_file,
            secret: self.show.then(|| secret.to_string()),
        })
    }
}

/// Where a secret went. As JSON it holds the path of the file, and the secret only when the
/// user asked to see it.
#[derive(Serialize)]
pub struct DeliveredSecret {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret_file: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret: Option<String>,
}

/// Redacts the secret.
impl fmt::Debug for DeliveredSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeliveredSecret")
            .field("secret_file", &self.secret_file)
            .field("secret", &self.secret.as_ref().map(|_| "[REDACTED]"))
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::{ErrorReport, classify};
    use crate::test_support::arguments;

    const SECRET: &str = "tcl_ck_k3x9Qm2v7B4n8C1z6W5x0R3t9Y2u7I4o1";

    fn delivery(args: &[&str]) -> SecretDelivery {
        arguments(args)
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
    #[case::both(&["--secret-file", "key.txt", "--show-secret"])]
    fn given_a_file_or_show_secret_when_checking_then_the_command_goes_on(#[case] args: &[&str]) {
        let checked = delivery(args).check();

        assert!(checked.is_ok());
    }

    #[test]
    fn given_a_new_file_when_delivering_then_it_holds_the_secret_and_the_secret_is_not_shown() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("key.txt");
        let staged = delivery(&["--secret-file", path.to_str().unwrap()])
            .stage()
            .unwrap();

        let delivered = staged.deliver(SECRET).unwrap();

        assert_eq!(std::fs::read_to_string(&path).unwrap().trim(), SECRET);
        assert_eq!(delivered.secret_file, Some(path));
        assert_eq!(delivered.secret, None);
    }

    #[cfg(unix)]
    #[test]
    fn given_a_new_file_when_delivering_then_only_its_owner_can_read_it() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("key.txt");
        let staged = delivery(&["--secret-file", path.to_str().unwrap()])
            .stage()
            .unwrap();

        staged.deliver(SECRET).unwrap();

        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn given_show_secret_alone_when_delivering_then_it_is_shown_and_no_file_is_named() {
        let staged = delivery(&["--show-secret"]).stage().unwrap();

        let delivered = staged.deliver(SECRET).unwrap();

        assert_eq!(delivered.secret.as_deref(), Some(SECRET));
        assert_eq!(delivered.secret_file, None);
    }

    #[test]
    fn given_a_file_and_show_secret_when_delivering_then_both_hold_the_secret() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("key.txt");
        let args = ["--secret-file", path.to_str().unwrap(), "--show-secret"];
        let staged = delivery(&args).stage().unwrap();

        let delivered = staged.deliver(SECRET).unwrap();

        assert!(path.is_file());
        assert_eq!(delivered.secret.as_deref(), Some(SECRET));
    }

    #[test]
    fn given_a_secret_in_a_file_when_reporting_it_as_json_then_the_path_is_there_and_the_secret_is_not()
     {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("key.txt");
        let staged = delivery(&["--secret-file", path.to_str().unwrap()])
            .stage()
            .unwrap();
        let delivered = staged.deliver(SECRET).unwrap();

        let json = serde_json::to_string(&delivered).unwrap();

        assert!(json.contains("secret_file"), "{json}");
        assert!(!json.contains(SECRET), "{json}");
    }

    #[test]
    fn given_a_delivered_secret_when_printing_it_for_debugging_then_the_secret_is_redacted() {
        let delivered = delivery(&["--show-secret"])
            .stage()
            .unwrap()
            .deliver(SECRET)
            .unwrap();

        let printed = format!("{delivered:?}");

        assert!(!printed.contains(SECRET), "{printed}");
    }

    #[test]
    fn given_an_existing_file_when_staging_without_force_then_it_conflicts_and_the_file_stays() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("key.txt");
        std::fs::write(&path, "kept").unwrap();

        let staged = delivery(&["--secret-file", path.to_str().unwrap()]).stage();

        let error = anyhow::Error::new(staged.unwrap_err());
        assert_eq!(classify(&error), ErrorKind::Conflict);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "kept");
    }

    #[test]
    fn given_an_existing_file_when_staging_with_force_then_delivering_replaces_it() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("key.txt");
        std::fs::write(&path, "replaced").unwrap();
        let args = ["--secret-file", path.to_str().unwrap(), "--force"];
        let staged = delivery(&args).stage().unwrap();

        staged.deliver(SECRET).unwrap();

        assert_eq!(std::fs::read_to_string(&path).unwrap().trim(), SECRET);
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

        let error = anyhow::Error::new(staged.unwrap_err());
        assert_eq!(classify(&error), ErrorKind::Usage);
    }

    #[test]
    fn given_a_place_that_does_not_exist_when_staging_then_it_fails_before_the_secret_exists() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("missing").join("key.txt");

        let staged = delivery(&["--secret-file", path.to_str().unwrap()]).stage();

        let error = anyhow::Error::new(staged.unwrap_err());
        assert_eq!(classify(&error), ErrorKind::Usage);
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
