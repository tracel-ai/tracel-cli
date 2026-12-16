use std::path::{Path, PathBuf};

use anyhow::Context;

use super::installer::Installer;
use super::receipt::Receipt;
use crate::error::{CliError, ErrorKind};

/// The `tracel` that is running, and who installed it.
pub enum Installation {
    /// The install script put it where it is and left a receipt, so it can replace itself.
    Managed {
        executable: PathBuf,
        /// The folder of the executable, where the receipt and the previous version are.
        directory: PathBuf,
        receipt: Receipt,
    },
    /// Something else did, and that is the one to update it.
    Unmanaged { installer: Installer },
}

impl Installation {
    /// Find the installation of the executable that is running.
    pub fn locate() -> anyhow::Result<Self> {
        let executable = std::env::current_exe()
            .and_then(|path| path.canonicalize())
            .context("Can't find where tracel is installed")?;
        let cargo_home = std::env::var_os("CARGO_HOME").map(PathBuf::from);
        Self::of(executable, cargo_home.as_deref())
    }

    fn of(executable: PathBuf, cargo_home: Option<&Path>) -> anyhow::Result<Self> {
        let directory = executable
            .parent()
            .ok_or_else(|| {
                CliError::new(
                    ErrorKind::Internal,
                    format!("'{}' is in no folder.", executable.display()),
                )
            })?
            .to_path_buf();
        Ok(match Receipt::read(&directory)? {
            Some(receipt) => Self::Managed {
                executable,
                directory,
                receipt,
            },
            None => Self::Unmanaged {
                installer: Installer::of(&executable, cargo_home),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn given_an_executable_with_a_receipt_when_locating_it_then_the_install_script_installed_it() {
        let directory = tempfile::tempdir().unwrap();
        fs::write(
            directory.path().join(".tracel-install.json"),
            r#"{"console_url":"https://console.tracel.ai/api","release_channel":"beta","pinned":true}"#,
        )
        .unwrap();

        let installation = Installation::of(directory.path().join("tracel"), None).unwrap();

        assert!(matches!(
            installation,
            Installation::Managed { receipt, .. } if receipt.pinned
        ));
    }

    #[test]
    fn given_an_executable_without_a_receipt_when_locating_it_then_its_folder_says_who_installed_it()
     {
        let directory = tempfile::tempdir().unwrap();
        let executable = directory.path().join(".cargo/bin/tracel");

        let installation = Installation::of(executable, None).unwrap();

        assert!(matches!(
            installation,
            Installation::Unmanaged {
                installer: Installer::Cargo
            }
        ));
    }
}
