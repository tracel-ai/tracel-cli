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
    staging: TempDir,
    /// Declared last, so the lock outlives the staging folder.
    _held: Held,
}

struct Held(File);

impl Drop for Held {
    fn drop(&mut self) {
        // A child being spawned shares the descriptor until it execs, so closing ours
        // alone would leave the folder locked for that long.
        let _ = self.0.unlock();
    }
}

impl UpdateLock {
    /// Take the lock of `directory`, which fails `FORBIDDEN` when the user can't write there
    /// and `CONFLICT` when another update holds it.
    pub fn take(directory: &Path) -> anyhow::Result<Self> {
        let path = directory.join(LOCK_NAME);
        let lock = open_lock(&path).map_err(|error| unopened(directory, &path, error))?;
        lock.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => CliError::new(
                ErrorKind::Conflict,
                format!(
                    "Another `tracel update` is running, and holds '{}'.",
                    path.display()
                ),
            )
            .into(),
            TryLockError::Error(error) => {
                anyhow::Error::new(error).context(format!("Can't lock '{}'", path.display()))
            }
        })?;
        let held = Held(lock);
        remove_left_over(directory);
        let staging = tempfile::Builder::new()
            .prefix(STAGING_PREFIX)
            .tempdir_in(directory)
            .map_err(|error| unwritable(directory, error))?;
        Ok(Self {
            staging,
            _held: held,
        })
    }

    /// The folder to download and unpack in, on the same disk as the executable.
    pub fn staging(&self) -> &Path {
        self.staging.path()
    }
}

/// Open the lock file, which only has to be readable to be locked: one that another user
/// made, such as by updating with sudo, is opened to read.
fn open_lock(path: &Path) -> io::Result<File> {
    // Windows can't lock a file opened only to append, so it is opened to read as well.
    let mut options = OpenOptions::new();
    options.read(true).append(true);
    match options.clone().create_new(true).open(path) {
        // Only a file made here: what is already there may be a link to someone's private
        // file, whose mode must not change.
        Ok(made) => {
            let_every_user_read(&made);
            Ok(made)
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            match options.create(true).open(path) {
                Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                    File::open(path).map_err(|_| error)
                }
                opened => opened,
            }
        }
        Err(error) => Err(error),
    }
}

/// Undo a umask that would keep other users from locking the folder. It changes nothing for
/// a lock file another user owns.
#[cfg(unix)]
fn let_every_user_read(lock: &File) {
    use std::os::unix::fs::PermissionsExt;

    if let Ok(metadata) = lock.metadata() {
        let readable = fs::Permissions::from_mode(metadata.permissions().mode() | 0o444);
        let _ = lock.set_permissions(readable);
    }
}

#[cfg(not(unix))]
fn let_every_user_read(_: &File) {}

fn unopened(directory: &Path, path: &Path, error: io::Error) -> anyhow::Error {
    match (error.kind(), path.exists()) {
        (io::ErrorKind::PermissionDenied, true) => CliError::new(
            ErrorKind::Forbidden,
            format!("Can't open '{}', the lock of the install.", path.display()),
        )
        .with_hint("Run the update with sudo, or delete that file.")
        .into(),
        _ => unwritable(directory, error),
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
    #[cfg(unix)]
    use rstest::rstest;

    use super::*;
    use crate::error::classify;

    #[test]
    fn given_an_update_running_when_taking_the_lock_then_the_refusal_names_its_file() {
        let directory = tempfile::tempdir().unwrap();
        let _running = UpdateLock::take(directory.path()).unwrap();

        let error = UpdateLock::take(directory.path()).err().unwrap();

        assert!(error.to_string().contains(LOCK_NAME), "{error}");
    }

    #[test]
    fn given_a_descriptor_still_shared_with_a_child_when_the_update_is_over_then_the_lock_is_free()
    {
        let directory = tempfile::tempdir().unwrap();
        let running = UpdateLock::take(directory.path()).unwrap();
        let _shared = running._held.0.try_clone().unwrap();
        drop(running);

        assert!(UpdateLock::take(directory.path()).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn given_a_lock_file_the_user_can_only_read_when_taking_the_lock_then_it_is_taken() {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(LOCK_NAME);
        fs::write(&path, "").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).unwrap();

        assert!(UpdateLock::take(directory.path()).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn given_a_lock_that_is_a_link_to_a_private_file_when_taking_it_then_the_file_stays_private() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let directory = tempfile::tempdir().unwrap();
        let private = directory.path().join("private");
        fs::write(&private, "secret").unwrap();
        fs::set_permissions(&private, fs::Permissions::from_mode(0o600)).unwrap();
        symlink(&private, directory.path().join(LOCK_NAME)).unwrap();

        drop(UpdateLock::take(directory.path()).unwrap());

        let mode = fs::metadata(&private).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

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
    #[rstest]
    #[case::never_updated(false)]
    #[case::updated_before(true)]
    fn given_a_folder_the_user_cannot_write_when_taking_the_lock_then_it_is_forbidden(
        #[case] has_lock_file: bool,
    ) {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().unwrap();
        if has_lock_file {
            fs::write(directory.path().join(LOCK_NAME), "").unwrap();
        }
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
