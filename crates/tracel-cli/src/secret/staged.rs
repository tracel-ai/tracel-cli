use std::io;

use super::delivered::DeliveredSecret;
use super::private_file::PrivateFile;
use crate::context::CliContext;
use crate::error::CliError;

/// A delivery made ready, waiting for the secret.
#[derive(Debug)]
pub struct StagedSecret {
    file: Option<PrivateFile>,
    show: bool,
}

/// A secret whose file couldn't be written, with what is left of it to show.
#[derive(Debug)]
pub struct SecretNotSaved {
    pub cause: io::Error,
    pub shown: DeliveredSecret,
}

impl StagedSecret {
    pub fn new(file: Option<PrivateFile>, show: bool) -> Self {
        Self { file, show }
    }

    /// Deliver `secret` where the user asked. When its file can't be written, which is after
    /// the secret exists, show it if the user asked to see it, and fail with what `lost` makes
    /// of the cause and of whether the secret was shown.
    pub fn deliver_or_explain(
        self,
        secret: &str,
        context: &CliContext,
        lost: impl FnOnce(&io::Error, bool) -> CliError,
    ) -> Result<DeliveredSecret, CliError> {
        self.deliver(secret).map_err(|unsaved| {
            let shown =
                unsaved.shown.secret.is_some() && context.output().event(&unsaved.shown).is_ok();
            lost(&unsaved.cause, shown)
        })
    }

    /// Put `secret` where the user asked: in the file, and in the result when they asked
    /// to see it. Fails when the file can't be written, which is after the secret exists, and
    /// then the error still holds the secret the user asked to see.
    pub fn deliver(self, secret: &str) -> Result<DeliveredSecret, SecretNotSaved> {
        let shown = self.show.then(|| secret.to_string());
        let Some(file) = self.file else {
            return Ok(DeliveredSecret {
                secret_file: None,
                secret: shown,
            });
        };
        match file.write_line(secret) {
            Ok(path) => Ok(DeliveredSecret {
                secret_file: Some(path),
                secret: shown,
            }),
            Err(cause) => Err(SecretNotSaved {
                cause,
                shown: DeliveredSecret {
                    secret_file: None,
                    secret: shown,
                },
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::delivery::SecretDelivery;
    use super::*;
    use crate::test_support::arguments;

    const SECRET: &str = "tcl_ck_k3x9Qm2v7B4n8C1z6W5x0R3t9Y2u7I4o1";

    fn staged(args: &[&str]) -> StagedSecret {
        arguments::<SecretDelivery>(args).stage().unwrap()
    }

    #[test]
    fn given_a_new_file_when_delivering_then_it_holds_the_secret_and_the_secret_is_not_shown() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("key.txt");

        let delivered = staged(&["--secret-file", path.to_str().unwrap()])
            .deliver(SECRET)
            .unwrap();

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

        staged(&["--secret-file", path.to_str().unwrap()])
            .deliver(SECRET)
            .unwrap();

        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn given_show_secret_alone_when_delivering_then_it_is_shown_and_no_file_is_named() {
        let delivered = staged(&["--show-secret"]).deliver(SECRET).unwrap();

        assert_eq!(delivered.secret.as_deref(), Some(SECRET));
        assert_eq!(delivered.secret_file, None);
    }

    #[test]
    fn given_a_file_and_show_secret_when_delivering_then_both_hold_the_secret() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("key.txt");
        let args = ["--secret-file", path.to_str().unwrap(), "--show-secret"];

        let delivered = staged(&args).deliver(SECRET).unwrap();

        assert!(path.is_file());
        assert_eq!(delivered.secret.as_deref(), Some(SECRET));
    }

    #[cfg(unix)]
    #[test]
    fn given_a_file_that_cannot_be_written_when_delivering_with_show_secret_then_the_secret_is_still_there_to_show()
     {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("key.txt");
        std::fs::write(&path, "replaced").unwrap();
        let args = [
            "--secret-file",
            path.to_str().unwrap(),
            "--force",
            "--show-secret",
        ];
        let staged = staged(&args);
        std::fs::remove_dir_all(folder.path()).unwrap();

        let unsaved = staged.deliver(SECRET).unwrap_err();

        assert_eq!(unsaved.shown.secret.as_deref(), Some(SECRET));
        assert_eq!(unsaved.shown.secret_file, None);
    }

    #[cfg(unix)]
    #[test]
    fn given_a_file_that_cannot_be_written_when_delivering_without_show_secret_then_nothing_is_left_to_show()
     {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("key.txt");
        std::fs::write(&path, "replaced").unwrap();
        let args = ["--secret-file", path.to_str().unwrap(), "--force"];
        let staged = staged(&args);
        std::fs::remove_dir_all(folder.path()).unwrap();

        let unsaved = staged.deliver(SECRET).unwrap_err();

        assert_eq!(unsaved.shown.secret, None);
    }
}
