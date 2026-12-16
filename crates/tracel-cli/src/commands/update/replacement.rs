use std::path::Path;

use crate::error::{CliError, ErrorKind};
use crate::installation::{Receipt, UpdateLock, replace_executable, reported_version};
use crate::transfer::{Product, Release, extract_executable};

/// Unpack the downloaded `archive` of `release`, check that the program in it is that
/// release, and put it in place of `executable`, with `receipt` replacing the one beside it.
/// It changes nothing until the program has run and said which version it is.
pub fn replace_with_release(
    archive: &Path,
    release: &Release,
    product: &Product,
    lock: &UpdateLock,
    executable: &Path,
    receipt: &Receipt,
) -> anyhow::Result<()> {
    let name = product.executable_name(release.platform);
    let unpacked = lock.staging().join(&name);
    extract_executable(archive, release.platform.archive_format(), &name, &unpacked)?;
    let reported = reported_version(&unpacked)?;
    if reported != release.version {
        return Err(CliError::new(
            ErrorKind::Internal,
            format!(
                "The release says it is {}, but its program says it is {reported}.",
                release.version
            ),
        )
        .with_hint("Nothing was changed.")
        .into());
    }
    let staged = receipt.stage(lock.staging())?;
    replace_executable(executable, &unpacked)?;
    staged.commit(executable.parent().unwrap_or(lock.staging()))
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use super::*;
    use crate::error::classify;
    use crate::transfer::release_fixtures::{linux_release, linux_release_labelled, path, product};

    /// A folder with an installed `tracel` that says it is 0.7.0, and a receipt.
    struct Installed {
        directory: tempfile::TempDir,
    }

    impl Installed {
        fn new() -> Self {
            let directory = tempfile::tempdir().unwrap();
            let executable = directory.path().join("tracel");
            fs::write(&executable, "#!/bin/sh\necho \"tracel 0.7.0\"\n").unwrap();
            fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
            Self { directory }
        }

        fn executable(&self) -> std::path::PathBuf {
            self.directory.path().join("tracel")
        }

        fn receipt(&self, pinned: bool) -> Receipt {
            Receipt {
                console_url: "https://console.tracel.ai/api".to_string(),
                release_channel: "beta".parse().unwrap(),
                pinned,
            }
        }
    }

    #[test]
    fn given_the_archive_of_a_release_when_replacing_then_the_program_of_the_release_runs_and_the_old_one_is_kept()
     {
        let installed = Installed::new();
        let lock = UpdateLock::take(installed.directory.path()).unwrap();
        let archive = path("tracel-cli-x86_64-linux.tar.gz");

        replace_with_release(
            &archive,
            &linux_release(),
            &product(),
            &lock,
            &installed.executable(),
            &installed.receipt(true),
        )
        .unwrap();

        let now = reported_version(&installed.executable()).unwrap();
        let before = reported_version(&installed.directory.path().join("tracel.previous")).unwrap();
        let receipt = Receipt::read(installed.directory.path()).unwrap();
        assert_eq!(
            (now.to_string(), before.to_string(), receipt),
            (
                "0.8.0".to_string(),
                "0.7.0".to_string(),
                Some(installed.receipt(true))
            )
        );
    }

    #[test]
    fn given_a_program_that_is_not_the_release_it_comes_in_when_replacing_then_nothing_changes() {
        let installed = Installed::new();
        let lock = UpdateLock::take(installed.directory.path()).unwrap();
        let archive = path("tracel-cli-x86_64-linux.tar.gz");

        let error = replace_with_release(
            &archive,
            &linux_release_labelled("0.9.0"),
            &product(),
            &lock,
            &installed.executable(),
            &installed.receipt(false),
        )
        .unwrap_err();

        assert_eq!(classify(&error), ErrorKind::Internal);
        assert_eq!(
            reported_version(&installed.executable())
                .unwrap()
                .to_string(),
            "0.7.0"
        );
        assert!(!installed.directory.path().join("tracel.previous").exists());
        assert_eq!(Receipt::read(installed.directory.path()).unwrap(), None);
    }
}
