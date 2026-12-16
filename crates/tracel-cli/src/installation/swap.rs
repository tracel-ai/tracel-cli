//! Swapping the executable for another program, keeping the one it replaces beside it as
//! its previous version.
//!
//! Until a swap has worked, the replaced program waits under a second name, so a failed or
//! killed one leaves the previous version as it was, or is finished by [`recover`].

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::Context;

use crate::error::{CliError, ErrorKind};

const PREVIOUS: &str = ".previous";
const REPLACED: &str = ".swap";
const MOVED_ASIDE: &str = ".running";

/// What a swap changed, which can be put back while its staging folder lasts.
pub struct Swap {
    executable: PathBuf,
    /// A copy of the previous version the swap overwrote, when there was one.
    older: Option<PathBuf>,
}

impl Swap {
    /// Put the executable and its previous version back as they were.
    pub fn undo(self) -> io::Result<()> {
        let previous = beside(&self.executable, PREVIOUS);
        exchange::put_in_place(&previous, &self.executable)?;
        match self.older {
            Some(older) => fs::rename(older, previous),
            None => Ok(()),
        }
    }
}

/// The executable that `executable` replaced, which waits beside it as `tracel.previous`. It
/// fails `NOT_FOUND` when there is none, or when it is the same program as `executable`.
pub fn previous_executable(executable: &Path) -> anyhow::Result<PathBuf> {
    let previous = beside(executable, PREVIOUS);
    match previous.is_file() && !same_program(&previous, executable) {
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

/// Put `incoming` where `executable` is, and keep the program it replaces as its previous
/// version. `incoming` may be that previous version, which exchanges the two. `staging` is
/// a folder on the same disk. Nothing changes when it fails.
pub fn swap_in(executable: &Path, incoming: &Path, staging: &Path) -> anyhow::Result<Swap> {
    let previous = beside(executable, PREVIOUS);
    let replaced = beside(executable, REPLACED);
    let older = previous.is_file().then(|| staging.join("older"));
    if let Some(older) = &older {
        keep_a_copy_as(&previous, older, staging)
            .with_context(|| format!("Can't keep '{}'", previous.display()))?;
    }
    keep_a_copy_as(executable, &replaced, staging)
        .with_context(|| format!("Can't keep '{}'", executable.display()))?;
    exchange::put_in_place(incoming, executable)
        .inspect_err(|_| {
            let _ = fs::remove_file(&replaced);
        })
        .with_context(|| format!("Can't replace '{}'", executable.display()))?;
    keep_as_previous(&replaced, &previous)
        .inspect_err(|_| {
            let _ = exchange::put_in_place(&replaced, executable);
        })
        .with_context(|| {
            format!(
                "Can't keep the version it replaces as '{}'",
                previous.display()
            )
        })?;
    Ok(Swap {
        executable: executable.to_path_buf(),
        older,
    })
}

/// Finish or drop what a killed swap left beside `executable`, and remove the programs
/// moved aside by earlier swaps that have stopped running.
pub fn recover(executable: &Path) {
    let replaced = beside(executable, REPLACED);
    if replaced.is_file() {
        let _ = match same_program(&replaced, executable) {
            true => fs::remove_file(&replaced),
            false => keep_as_previous(&replaced, &beside(executable, PREVIOUS)),
        };
    }
    remove_moved_aside(executable);
}

fn keep_as_previous(replaced: &Path, previous: &Path) -> io::Result<()> {
    fs::rename(replaced, previous)?;
    // A rename between two links of one file leaves both.
    let _ = fs::remove_file(replaced);
    Ok(())
}

/// Copy `from` to `to` without a moment when `to` is half there: a link, or a copy made in
/// `staging` and renamed into place.
fn keep_a_copy_as(from: &Path, to: &Path, staging: &Path) -> io::Result<()> {
    // Windows can't remove any name of a running program, so it gets a copy of its own.
    if cfg!(unix) && fs::hard_link(from, to).is_ok() {
        return Ok(());
    }
    let copy = staging.join("copy");
    fs::copy(from, &copy)?;
    fs::rename(copy, to)
}

fn remove_moved_aside(executable: &Path) {
    let Some(directory) = executable.parent() else {
        return;
    };
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let aside = beside(executable, MOVED_ASIDE);
    let prefix = aside.file_name().unwrap_or_default().to_string_lossy();
    entries
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with(prefix.as_ref())
        })
        .for_each(|entry| {
            let _ = fs::remove_file(entry.path());
        });
}

fn same_program(one: &Path, other: &Path) -> bool {
    matches!((fs::read(one), fs::read(other)), (Ok(one), Ok(other)) if one == other)
}

fn beside(executable: &Path, suffix: &str) -> PathBuf {
    let mut name: OsString = executable.file_name().unwrap_or_default().to_owned();
    name.push(suffix);
    executable.with_file_name(name)
}

/// Putting a program where the executable is, which differs because a running program can
/// be replaced by a file but only renamed on Windows.
#[cfg(unix)]
mod exchange {
    use super::*;

    /// Rename `new` over `executable`, which is one step, so there is always a `tracel`.
    pub fn put_in_place(new: &Path, executable: &Path) -> io::Result<()> {
        fs::rename(new, executable)
    }
}

#[cfg(windows)]
mod exchange {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    /// Put `new` where `executable` is. The running file can't be overwritten but it can be
    /// renamed, so it is moved aside first, and back when `new` can't take its place. There
    /// is no `executable` between the two renames.
    pub fn put_in_place(new: &Path, executable: &Path) -> io::Result<()> {
        // A name of its own, since a program moved aside earlier may still be running.
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let aside = beside(
            executable,
            &format!("{MOVED_ASIDE}-{}-{nanos}", std::process::id()),
        );
        fs::rename(executable, &aside)?;
        fs::rename(new, executable).inspect_err(|_| {
            let _ = fs::rename(&aside, executable);
        })?;
        let _ = fs::remove_file(&aside);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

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
            fs::create_dir(directory.path().join("staging")).unwrap();
            Self {
                directory,
                executable,
            }
        }

        fn and_previous(self, previous: Option<&str>) -> Self {
            match previous {
                Some(previous) => self.with_file("tracel.previous", previous),
                None => self,
            }
        }

        fn with_file(self, name: &str, contents: &str) -> Self {
            fs::write(self.directory.path().join(name), contents).unwrap();
            self
        }

        fn new_build(&self, contents: &str) -> PathBuf {
            let path = self.staging().join("new");
            fs::write(&path, contents).unwrap();
            path
        }

        fn staging(&self) -> PathBuf {
            self.directory.path().join("staging")
        }

        fn swap_in(&self, incoming: &Path) -> anyhow::Result<Swap> {
            swap_in(&self.executable, incoming, &self.staging())
        }

        fn running(&self) -> String {
            fs::read_to_string(&self.executable).unwrap()
        }

        fn previous(&self) -> Option<String> {
            fs::read_to_string(self.directory.path().join("tracel.previous")).ok()
        }

        fn files(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(self.directory.path())
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .filter(|name| name != "staging")
                .collect();
            names.sort();
            names
        }
    }

    #[test]
    fn given_a_new_build_when_swapping_it_in_then_the_old_one_is_kept_as_previous() {
        let installed = Installed::with("0.8.0");

        installed.swap_in(&installed.new_build("0.9.0")).unwrap();

        assert_eq!(installed.running(), "0.9.0");
        assert_eq!(installed.previous().as_deref(), Some("0.8.0"));
        assert_eq!(installed.files(), ["tracel", "tracel.previous"]);
    }

    #[test]
    fn given_a_previous_version_when_swapping_in_a_new_build_then_only_the_last_is_kept() {
        let installed = Installed::with("0.9.0").and_previous(Some("0.8.0"));

        installed.swap_in(&installed.new_build("0.10.0")).unwrap();

        assert_eq!(installed.previous().as_deref(), Some("0.9.0"));
    }

    #[test]
    fn given_a_build_that_is_gone_when_swapping_it_in_then_both_versions_stay_as_they_were() {
        let installed = Installed::with("0.9.0").and_previous(Some("0.8.0"));
        let missing = installed.staging().join("missing");

        let error = installed.swap_in(&missing).err().unwrap();

        assert!(error.to_string().contains("Can't replace"), "{error}");
        assert_eq!(installed.running(), "0.9.0");
        assert_eq!(installed.previous().as_deref(), Some("0.8.0"));
        assert_eq!(installed.files(), ["tracel", "tracel.previous"]);
    }

    #[test]
    fn given_a_previous_version_when_swapping_it_in_then_the_two_are_exchanged() {
        let installed = Installed::with("0.9.0").and_previous(Some("0.8.0"));
        let previous = previous_executable(&installed.executable).unwrap();

        installed.swap_in(&previous).unwrap();

        assert_eq!(installed.running(), "0.8.0");
        assert_eq!(installed.previous().as_deref(), Some("0.9.0"));
        assert_eq!(installed.files(), ["tracel", "tracel.previous"]);
    }

    #[rstest]
    #[case::after_a_first_update(None)]
    #[case::after_a_later_update(Some("0.7.0"))]
    fn given_a_swap_when_undoing_it_then_both_versions_are_as_before(
        #[case] previous: Option<&str>,
    ) {
        let installed = Installed::with("0.8.0").and_previous(previous);
        let swap = installed.swap_in(&installed.new_build("0.9.0")).unwrap();

        swap.undo().unwrap();

        assert_eq!(installed.running(), "0.8.0");
        assert_eq!(installed.previous().as_deref(), previous);
    }

    #[rstest]
    #[case::there_is_none(None)]
    #[case::it_is_the_same_program(Some("0.8.0"))]
    fn given_no_other_version_when_looking_for_the_previous_one_then_it_is_not_found(
        #[case] previous: Option<&str>,
    ) {
        let installed = Installed::with("0.8.0").and_previous(previous);

        let error = previous_executable(&installed.executable).unwrap_err();

        assert_eq!(classify(&error), ErrorKind::NotFound);
    }

    #[cfg(unix)]
    #[test]
    fn given_a_previous_that_links_the_executable_when_swapping_in_then_no_scratch_file_is_left() {
        let installed = Installed::with("0.8.0");
        fs::hard_link(
            &installed.executable,
            installed.directory.path().join("tracel.previous"),
        )
        .unwrap();

        installed.swap_in(&installed.new_build("0.9.0")).unwrap();

        assert_eq!(installed.files(), ["tracel", "tracel.previous"]);
    }

    /// `tracel.swap` holds the program that was running when the killed swap started.
    #[rstest]
    #[case::before_replacing_the_executable("0.9.0", Some("0.8.0"), "0.9.0", "0.8.0")]
    #[case::while_going_back("0.8.0", None, "0.9.0", "0.9.0")]
    #[case::before_keeping_the_replaced_one("0.10.0", Some("0.8.0"), "0.9.0", "0.9.0")]
    fn given_a_swap_that_was_killed_when_recovering_then_the_right_previous_version_is_left(
        #[case] running: &str,
        #[case] previous: Option<&str>,
        #[case] replaced: &str,
        #[case] left: &str,
    ) {
        let installed = Installed::with(running)
            .and_previous(previous)
            .with_file("tracel.swap", replaced);

        recover(&installed.executable);

        assert_eq!(installed.previous().as_deref(), Some(left));
        assert_eq!(installed.files(), ["tracel", "tracel.previous"]);
    }

    #[test]
    fn given_programs_moved_aside_by_earlier_swaps_when_recovering_then_they_are_removed() {
        let installed = Installed::with("0.9.0")
            .with_file("tracel.running-1-2", "0.7.0")
            .with_file("tracel.running-3-4", "0.8.0");

        recover(&installed.executable);

        assert_eq!(installed.files(), ["tracel"]);
    }
}
