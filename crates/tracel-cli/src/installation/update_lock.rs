use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;

use tempfile::TempDir;

use crate::error::{CliError, ErrorKind};

const LOCK_NAME: &str = ".tracel-update.lock";
const STAGING_PREFIX: &str = ".tracel-update-";

/// The right to change the installation in a folder, which one `tracel` has at a time, and
/// a folder of its own beside the executable for what an update downloads and builds.
/// Both go when it is dropped, whatever the update did.
pub struct UpdateLock {
    _lock: File,
    staging: TempDir,
}

impl UpdateLock {
    /// Take the lock of `directory`, which fails `FORBIDDEN` when the user can't write there
    /// and `CONFLICT` when another update holds it.
    pub fn take(directory: &Path) -> anyhow::Result<Self> {
        let lock = OpenOptions::new()
            .create(true)
            .append(true)
            .open(directory.join(LOCK_NAME))
            .map_err(|error| unwritable(directory, error))?;
        lock.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => {
                CliError::new(ErrorKind::Conflict, "Another `tracel update` is running.").into()
            }
            TryLockError::Error(error) => {
                anyhow::Error::new(error).context("Can't lock the install")
            }
        })?;
        remove_left_over(directory);
        let staging = tempfile::Builder::new()
            .prefix(STAGING_PREFIX)
            .tempdir_in(directory)
            .map_err(|error| unwritable(directory, error))?;
        Ok(Self {
            _lock: lock,
            staging,
        })
    }

    /// The folder to download and unpack in, on the same disk as the executable.
    pub fn staging(&self) -> &Path {
        self.staging.path()
    }
}

/// An earlier update that was killed leaves its folder. The lock says none is running.
fn remove_left_over(directory: &Path) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    entries
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with(STAGING_PREFIX)
        })
        .for_each(|entry| {
            let _ = fs::remove_dir_all(entry.path());
        });
}

fn unwritable(directory: &Path, error: io::Error) -> anyhow::Error {
    match error.kind() {
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => CliError::new(
            ErrorKind::Forbidden,
            format!(
                "Can't write to '{}', where tracel is installed.",
                directory.display()
            ),
        )
        .with_hint("Run the update with sudo, or install tracel in your home folder.")
        .into(),
        _ => anyhow::Error::new(error).context(format!("Can't write to '{}'", directory.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::classify;

    #[test]
    fn given_an_update_running_when_taking_the_lock_then_it_is_a_conflict() {
        let directory = tempfile::tempdir().unwrap();
        let _running = UpdateLock::take(directory.path()).unwrap();

        let error = UpdateLock::take(directory.path()).err().unwrap();

        assert_eq!(classify(&error), ErrorKind::Conflict);
    }

    #[test]
    fn given_the_update_that_ran_is_over_when_taking_the_lock_then_it_is_free() {
        let directory = tempfile::tempdir().unwrap();
        drop(UpdateLock::take(directory.path()).unwrap());

        assert!(UpdateLock::take(directory.path()).is_ok());
    }

    #[test]
    fn given_an_update_that_is_over_when_looking_in_the_folder_then_it_left_only_the_lock() {
        let directory = tempfile::tempdir().unwrap();
        drop(UpdateLock::take(directory.path()).unwrap());

        let names: Vec<_> = fs::read_dir(directory.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();

        assert_eq!(names, [LOCK_NAME]);
    }

    #[test]
    fn given_an_update_that_was_killed_when_taking_the_lock_then_its_folder_is_removed() {
        let directory = tempfile::tempdir().unwrap();
        let left_over = directory.path().join(".tracel-update-killed");
        fs::create_dir(&left_over).unwrap();
        fs::write(left_over.join("archive"), b"half").unwrap();

        let _lock = UpdateLock::take(directory.path()).unwrap();

        assert!(!left_over.exists());
    }

    #[test]
    fn given_a_lock_when_asking_for_its_staging_folder_then_it_is_inside_the_install_folder() {
        let directory = tempfile::tempdir().unwrap();

        let lock = UpdateLock::take(directory.path()).unwrap();

        assert_eq!(lock.staging().parent(), Some(directory.path()));
    }

    #[cfg(unix)]
    #[test]
    fn given_a_folder_the_user_cannot_write_when_taking_the_lock_then_it_is_forbidden() {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().unwrap();
        fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o555)).unwrap();
        let superuser = fs::File::create(directory.path().join("probe")).is_ok();
        let taken = UpdateLock::take(directory.path());
        fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o755)).unwrap();
        if superuser {
            return; // The superuser writes anywhere, so there is nothing to forbid.
        }

        assert_eq!(classify(&taken.err().unwrap()), ErrorKind::Forbidden);
    }
}
