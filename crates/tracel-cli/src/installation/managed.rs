use std::path::{Path, PathBuf};

use anyhow::Context;

use super::permissions::keep_access;
use super::probe::reported_version;
use super::receipt::Receipt;
use super::swap::{previous_executable, recover, swap_in};
use super::update_lock::UpdateLock;
use crate::error::{CliError, ErrorKind};
use crate::transfer::Version;

/// An installation the install script made, which `tracel` can change once it has
/// [locked](Self::lock) it.
pub struct ManagedInstallation {
    executable: PathBuf,
    /// The folder of the executable, where the receipt and the previous version are.
    directory: PathBuf,
    receipt: Receipt,
}

/// An installation no other `tracel` changes while this lives. Each of its changes consumes
/// it, and one that fails leaves the installation as it was.
pub struct LockedInstallation {
    installation: ManagedInstallation,
    lock: UpdateLock,
}

impl ManagedInstallation {
    /// The installation of `executable`, when the install script left a receipt beside it.
    pub fn of(executable: &Path) -> anyhow::Result<Option<Self>> {
        let directory = executable.parent().ok_or_else(|| {
            CliError::new(
                ErrorKind::Internal,
                format!("'{}' is in no folder.", executable.display()),
            )
        })?;
        Ok(Receipt::read(directory)?.map(|receipt| Self {
            executable: executable.to_path_buf(),
            directory: directory.to_path_buf(),
            receipt,
        }))
    }

    pub fn receipt(&self) -> &Receipt {
        &self.receipt
    }

    /// Take the right to change the installation, and clean up after a change that was
    /// killed.
    ///
    /// It fails `FORBIDDEN` when the user can't write where `tracel` is installed, and
    /// `CONFLICT` when another update holds the lock.
    pub fn lock(self) -> anyhow::Result<LockedInstallation> {
        let lock = UpdateLock::take(&self.directory)?;
        recover(&self.executable);
        Ok(LockedInstallation {
            installation: self,
            lock,
        })
    }
}

impl LockedInstallation {
    pub fn receipt(&self) -> &Receipt {
        &self.installation.receipt
    }

    /// The folder to download and unpack in, on the same disk as the executable.
    pub fn staging(&self) -> &Path {
        self.lock.staging()
    }

    /// Put `build`, which is in the staging folder, where the executable is, keep the
    /// executable as the previous version, and replace the receipt with `receipt`.
    pub fn replace(self, build: &Path, receipt: &Receipt) -> anyhow::Result<()> {
        let executable = &self.installation.executable;
        keep_access(executable, build)
            .with_context(|| format!("Can't replace '{}'", executable.display()))?;
        self.swap_and_record(build, receipt)
    }

    /// Go back to the previous version, pinned to it, and return which version it is. The
    /// version it replaces becomes the previous one.
    ///
    /// It fails `NOT_FOUND` when there is no previous version.
    pub fn roll_back(self) -> anyhow::Result<Version> {
        let previous = previous_executable(&self.installation.executable)?;
        let version = reported_version(&previous)?;
        let pinned = Receipt {
            pinned: true,
            ..self.receipt().clone()
        };
        self.swap_and_record(&previous, &pinned)?;
        Ok(version)
    }

    /// Replace the receipt with `receipt`, leaving the executable as it is.
    pub fn keep(self, receipt: &Receipt) -> anyhow::Result<()> {
        match receipt == self.receipt() {
            true => Ok(()),
            false => receipt
                .stage(self.staging(), &self.installation.directory)?
                .commit(),
        }
    }

    fn swap_and_record(&self, incoming: &Path, receipt: &Receipt) -> anyhow::Result<()> {
        let staged = receipt.stage(self.staging(), &self.installation.directory)?;
        let swap = swap_in(&self.installation.executable, incoming, self.staging())?;
        staged.commit().map_err(|error| match swap.undo() {
            Ok(()) => error,
            Err(undo) => error.context(format!(
                "Can't put '{}' back ({undo})",
                self.installation.executable.display()
            )),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const RECEIPT: &str = ".tracel-install.json";

    fn receipt(channel: &str, pinned: bool) -> Receipt {
        Receipt {
            console_url: "https://console.tracel.ai/api".to_string(),
            release_channel: channel.parse().unwrap(),
            pinned,
        }
    }

    /// A folder with a receipt of the stable channel, an executable and, when `previous`
    /// is one, a previous version.
    fn installed(previous: Option<&str>) -> (tempfile::TempDir, ManagedInstallation) {
        let directory = tempfile::tempdir().unwrap();
        let executable = directory.path().join("tracel");
        fs::write(&executable, "0.8.0").unwrap();
        if let Some(previous) = previous {
            fs::write(directory.path().join("tracel.previous"), previous).unwrap();
        }
        fs::write(
            directory.path().join(RECEIPT),
            serde_json::to_string(&receipt("stable", false)).unwrap(),
        )
        .unwrap();
        let installation = ManagedInstallation::of(&executable).unwrap().unwrap();
        (directory, installation)
    }

    fn build(installation: &LockedInstallation) -> PathBuf {
        let path = installation.staging().join("tracel");
        fs::write(&path, "0.9.0").unwrap();
        path
    }

    fn read(directory: &tempfile::TempDir, name: &str) -> Option<String> {
        fs::read_to_string(directory.path().join(name)).ok()
    }

    /// Make the receipt a folder that holds something, which no file can be renamed over.
    fn break_the_receipt(directory: &tempfile::TempDir) {
        let receipt = directory.path().join(RECEIPT);
        fs::remove_file(&receipt).unwrap();
        fs::create_dir_all(receipt.join("in the way")).unwrap();
    }

    #[test]
    fn given_a_build_when_replacing_then_it_is_installed_with_its_receipt() {
        let (directory, installation) = installed(None);
        let installation = installation.lock().unwrap();
        let build = build(&installation);

        installation
            .replace(&build, &receipt("beta", true))
            .unwrap();

        assert_eq!(read(&directory, "tracel").as_deref(), Some("0.9.0"));
        assert_eq!(
            read(&directory, "tracel.previous").as_deref(),
            Some("0.8.0")
        );
        assert_eq!(
            Receipt::read(directory.path()).unwrap(),
            Some(receipt("beta", true))
        );
    }

    #[test]
    fn given_a_receipt_that_cannot_be_replaced_when_replacing_then_both_versions_stay_as_they_were()
    {
        let (directory, installation) = installed(Some("0.7.0"));
        let installation = installation.lock().unwrap();
        let build = build(&installation);
        break_the_receipt(&directory);

        let error = installation
            .replace(&build, &receipt("beta", false))
            .unwrap_err();

        assert!(error.to_string().contains(RECEIPT), "{error}");
        assert_eq!(read(&directory, "tracel").as_deref(), Some("0.8.0"));
        assert_eq!(
            read(&directory, "tracel.previous").as_deref(),
            Some("0.7.0")
        );
    }

    #[cfg(unix)]
    #[test]
    fn given_a_receipt_that_cannot_be_replaced_when_rolling_back_then_both_versions_stay_as_they_were()
     {
        use std::os::unix::fs::PermissionsExt;

        let previous = "#!/bin/sh\necho \"tracel 0.7.0\"\n";
        let (directory, installation) = installed(Some(previous));
        fs::set_permissions(
            directory.path().join("tracel.previous"),
            fs::Permissions::from_mode(0o755),
        )
        .unwrap();
        let installation = installation.lock().unwrap();
        break_the_receipt(&directory);

        let error = installation.roll_back().unwrap_err();

        assert!(error.to_string().contains(RECEIPT), "{error}");
        assert_eq!(read(&directory, "tracel").as_deref(), Some("0.8.0"));
        assert_eq!(
            read(&directory, "tracel.previous").as_deref(),
            Some(previous)
        );
    }

    #[cfg(unix)]
    #[test]
    fn given_an_executable_only_its_owner_runs_when_replacing_then_the_new_one_is_the_same() {
        use std::os::unix::fs::PermissionsExt;

        let (directory, installation) = installed(None);
        let executable = directory.path().join("tracel");
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
        let installation = installation.lock().unwrap();
        let build = build(&installation);
        fs::set_permissions(&build, fs::Permissions::from_mode(0o755)).unwrap();

        installation
            .replace(&build, &receipt("stable", false))
            .unwrap();

        let mode = fs::metadata(&executable).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    #[test]
    fn given_the_receipt_it_has_when_keeping_it_then_the_file_is_left_alone() {
        let (directory, installation) = installed(None);
        let installation = installation.lock().unwrap();
        fs::write(directory.path().join(RECEIPT), "untouched").unwrap();

        installation.keep(&receipt("stable", false)).unwrap();

        assert_eq!(read(&directory, RECEIPT).as_deref(), Some("untouched"));
    }

    #[test]
    fn given_another_receipt_when_keeping_it_then_only_the_receipt_changes() {
        let (directory, installation) = installed(None);

        installation
            .lock()
            .unwrap()
            .keep(&receipt("beta", false))
            .unwrap();

        assert_eq!(
            Receipt::read(directory.path()).unwrap(),
            Some(receipt("beta", false))
        );
        assert_eq!(read(&directory, "tracel").as_deref(), Some("0.8.0"));
    }

    #[test]
    fn given_an_update_that_was_killed_when_locking_then_its_replaced_version_is_the_previous_one()
    {
        let (directory, installation) = installed(Some("0.7.0"));
        fs::write(directory.path().join("tracel.swap"), "0.6.0").unwrap();

        let _locked = installation.lock().unwrap();

        assert_eq!(
            read(&directory, "tracel.previous").as_deref(),
            Some("0.6.0")
        );
    }
}
