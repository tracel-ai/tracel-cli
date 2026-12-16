use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::Context;

use crate::error::{CliError, ErrorKind};

fn previous_of(executable: &Path) -> PathBuf {
    beside(executable, ".previous")
}

/// The executable that `executable` replaced, which waits beside it as `tracel.previous`. It
/// fails `NOT_FOUND` when no update has replaced one.
pub fn previous_executable(executable: &Path) -> anyhow::Result<PathBuf> {
    let previous = previous_of(executable);
    match previous.is_file() {
        true => Ok(previous),
        false => Err(CliError::new(
            ErrorKind::NotFound,
            "There is no earlier tracel to go back to.",
        )
        .with_hint(
            "An update keeps the version it replaces, and `tracel update --rollback` goes back to it.",
        )
        .into()),
    }
}

/// A name for a file that exists only while the executable is being exchanged.
fn scratch_of(executable: &Path) -> PathBuf {
    beside(executable, ".swap")
}

fn beside(executable: &Path, suffix: &str) -> PathBuf {
    let mut name: OsString = executable.file_name().unwrap_or_default().to_owned();
    name.push(suffix);
    executable.with_file_name(name)
}

/// Put `new`, which is in the same folder, where `executable` is, and keep the executable it
/// replaces as its previous one. Nothing changes when it fails.
pub fn replace_executable(executable: &Path, new: &Path) -> anyhow::Result<()> {
    let previous = previous_of(executable);
    exchange::keep_a_copy_as(executable, &previous)
        .with_context(|| format!("Can't keep '{}'", executable.display()))?;
    exchange::put_in_place(new, executable)
        .with_context(|| format!("Can't replace '{}'", executable.display()))
}

/// Exchange `executable` and its previous version, so that exchanging again goes back.
/// It fails `NOT_FOUND` when there is no previous version, and changes nothing.
pub fn exchange_with_previous(executable: &Path) -> anyhow::Result<()> {
    let previous = previous_executable(executable)?;
    let scratch = scratch_of(executable);
    exchange::keep_a_copy_as(executable, &scratch)
        .with_context(|| format!("Can't keep '{}'", executable.display()))?;
    exchange::put_in_place(&previous, executable)
        .with_context(|| format!("Can't replace '{}'", executable.display()))?;
    fs::rename(&scratch, &previous).with_context(|| {
        format!(
            "Can't keep the version it replaced as '{}'",
            previous.display()
        )
    })
}

/// The renames that make a replacement atomic, which differ because a running program
/// can be replaced by a file but only renamed on Windows.
#[cfg(unix)]
mod exchange {
    use super::*;

    /// Copy `executable` to `copy` without a moment when `copy` is half there: a link,
    /// or a copy renamed into place where the disk can't link.
    pub fn keep_a_copy_as(executable: &Path, copy: &Path) -> io::Result<()> {
        let staged = super::beside(copy, ".new");
        let _ = fs::remove_file(&staged);
        fs::hard_link(executable, &staged).or_else(|_| fs::copy(executable, &staged).map(drop))?;
        fs::rename(&staged, copy)
    }

    /// Rename `new` over `executable`, which is one step, so there is always a `tracel`.
    pub fn put_in_place(new: &Path, executable: &Path) -> io::Result<()> {
        fs::rename(new, executable)
    }
}

#[cfg(windows)]
mod exchange {
    use super::*;

    /// Copy `executable` to `copy`, replacing the one there.
    pub fn keep_a_copy_as(executable: &Path, copy: &Path) -> io::Result<()> {
        match fs::remove_file(copy) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        fs::copy(executable, copy).map(drop)
    }

    /// Put `new` where `executable` is. The running file can't be overwritten but it can be
    /// renamed, so it is moved aside first, and back when `new` can't take its place.
    pub fn put_in_place(new: &Path, executable: &Path) -> io::Result<()> {
        let running = super::beside(executable, ".running");
        let _ = fs::remove_file(&running);
        fs::rename(executable, &running)?;
        fs::rename(new, executable).inspect_err(|_| {
            let _ = fs::rename(&running, executable);
        })?;
        let _ = fs::remove_file(&running);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::classify;

    struct Installed {
        directory: tempfile::TempDir,
        executable: PathBuf,
    }

    impl Installed {
        fn with(contents: &str) -> Self {
            let directory = tempfile::tempdir().unwrap();
            let executable = directory.path().join("tracel");
            fs::write(&executable, contents).unwrap();
            Self {
                directory,
                executable,
            }
        }

        fn new_build(&self, contents: &str) -> PathBuf {
            let path = self.directory.path().join("new");
            fs::write(&path, contents).unwrap();
            path
        }

        fn running(&self) -> String {
            fs::read_to_string(&self.executable).unwrap()
        }

        fn previous(&self) -> Option<String> {
            fs::read_to_string(previous_of(&self.executable)).ok()
        }

        fn files(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(self.directory.path())
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
    }

    #[test]
    fn given_a_new_build_when_replacing_the_executable_then_the_old_one_is_kept_as_previous() {
        let installed = Installed::with("0.8.0");
        let new = installed.new_build("0.9.0");

        replace_executable(&installed.executable, &new).unwrap();

        assert_eq!(installed.running(), "0.9.0");
        assert_eq!(installed.previous().as_deref(), Some("0.8.0"));
        assert_eq!(installed.files(), ["tracel", "tracel.previous"]);
    }

    #[test]
    fn given_an_earlier_update_when_replacing_the_executable_again_then_only_the_last_is_kept() {
        let installed = Installed::with("0.8.0");
        replace_executable(&installed.executable, &installed.new_build("0.9.0")).unwrap();

        replace_executable(&installed.executable, &installed.new_build("0.10.0")).unwrap();

        assert_eq!(installed.running(), "0.10.0");
        assert_eq!(installed.previous().as_deref(), Some("0.9.0"));
    }

    #[test]
    fn given_a_build_that_is_gone_when_replacing_the_executable_then_it_fails_and_the_executable_runs_on()
     {
        let installed = Installed::with("0.8.0");
        let missing = installed.directory.path().join("missing");

        let error = replace_executable(&installed.executable, &missing).unwrap_err();

        assert!(error.to_string().contains("Can't replace"), "{error}");
        assert_eq!(installed.running(), "0.8.0");
    }

    #[test]
    fn given_a_previous_version_when_exchanging_then_the_executable_goes_back_and_exchanging_again_goes_forward()
     {
        let installed = Installed::with("0.8.0");
        replace_executable(&installed.executable, &installed.new_build("0.9.0")).unwrap();

        exchange_with_previous(&installed.executable).unwrap();
        let after_going_back = (installed.running(), installed.previous());
        exchange_with_previous(&installed.executable).unwrap();

        assert_eq!(
            after_going_back,
            ("0.8.0".to_string(), Some("0.9.0".to_string()))
        );
        assert_eq!(installed.running(), "0.9.0");
        assert_eq!(installed.files(), ["tracel", "tracel.previous"]);
    }

    #[test]
    fn given_no_previous_version_when_exchanging_then_nothing_is_found_and_nothing_changes() {
        let installed = Installed::with("0.8.0");

        let error = exchange_with_previous(&installed.executable).unwrap_err();

        assert_eq!(classify(&error), ErrorKind::NotFound);
        assert_eq!(installed.files(), ["tracel"]);
    }
}
