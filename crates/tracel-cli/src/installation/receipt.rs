use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::Context;
use serde::{Deserialize, Serialize};
use url::Url;

use super::permissions::keep_access;
use crate::error::{CliError, ErrorKind};
use crate::transfer::ReleaseChannel;

const FILE_NAME: &str = ".tracel-install.json";

/// What the install script leaves beside the executable it installs: where it got it, which
/// release channel it follows and whether a version was asked for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    /// The API of the Tracel Console that served the executable.
    pub console_url: String,
    pub release_channel: ReleaseChannel,
    /// Whether the executable stays on the version it was given until told otherwise.
    #[serde(default)]
    pub pinned: bool,
}

/// A receipt written, in a folder of its own, that [`commit`](Self::commit) puts in place.
pub struct StagedReceipt {
    path: PathBuf,
    destination: PathBuf,
}

impl Receipt {
    /// The receipt in `directory`, when the install script left one.
    pub fn read(directory: &Path) -> anyhow::Result<Option<Self>> {
        let path = directory.join(FILE_NAME);
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text)
                .map(Some)
                .map_err(|error| unreadable(&path, &error)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(unreadable(&path, &error)),
        }
    }

    /// The API of the Tracel Console to ask for releases.
    pub fn console_api(&self) -> anyhow::Result<Url> {
        Url::parse(&self.console_url).map_err(|error| {
            CliError::new(
                ErrorKind::Internal,
                format!("The install record names '{}': {error}", self.console_url),
            )
            .with_hint(REPAIR)
            .into()
        })
    }

    /// Write this receipt into `staging`, which is beside the executable, so that
    /// committing it to `directory` later is one rename. It keeps who can read the receipt
    /// it replaces.
    pub fn stage(&self, staging: &Path, directory: &Path) -> anyhow::Result<StagedReceipt> {
        let path = staging.join(FILE_NAME);
        let destination = directory.join(FILE_NAME);
        let text = serde_json::to_string(self).context("Can't write the install record")?;
        fs::write(&path, format!("{text}\n"))
            .and_then(|()| match keep_access(&destination, &path) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                kept => kept,
            })
            .with_context(|| format!("Can't write '{}'", path.display()))?;
        Ok(StagedReceipt { path, destination })
    }
}

impl StagedReceipt {
    /// Replace the receipt of the folder it was staged for with this one.
    pub fn commit(self) -> anyhow::Result<()> {
        fs::rename(&self.path, &self.destination)
            .with_context(|| format!("Can't replace '{}'", self.destination.display()))
    }
}

const REPAIR: &str = "Run the install command again to repair it.";

fn unreadable(path: &Path, error: &dyn std::fmt::Display) -> anyhow::Error {
    CliError::new(
        ErrorKind::Internal,
        format!(
            "Can't read the install record '{}': {error}",
            path.display()
        ),
    )
    .with_hint(REPAIR)
    .into()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::classify;

    fn receipt(channel: &str, pinned: bool) -> Receipt {
        Receipt {
            console_url: "https://console.tracel.ai/api".to_string(),
            release_channel: channel.parse().unwrap(),
            pinned,
        }
    }

    #[test]
    fn given_a_folder_without_a_receipt_when_reading_it_then_there_is_none() {
        let directory = tempfile::tempdir().unwrap();

        assert_eq!(Receipt::read(directory.path()).unwrap(), None);
    }

    #[rstest]
    #[case::following_a_channel(receipt("stable", false))]
    #[case::pinned(receipt("beta", true))]
    fn given_a_committed_receipt_when_reading_the_folder_then_it_is_the_one_staged(
        #[case] staged: Receipt,
    ) {
        let directory = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir_in(directory.path()).unwrap();

        staged
            .stage(staging.path(), directory.path())
            .unwrap()
            .commit()
            .unwrap();

        assert_eq!(Receipt::read(directory.path()).unwrap(), Some(staged));
    }

    #[test]
    fn given_a_receipt_when_committing_another_then_the_new_one_replaces_it() {
        let directory = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir_in(directory.path()).unwrap();
        receipt("stable", false)
            .stage(staging.path(), directory.path())
            .unwrap()
            .commit()
            .unwrap();

        receipt("beta", true)
            .stage(staging.path(), directory.path())
            .unwrap()
            .commit()
            .unwrap();

        let read = Receipt::read(directory.path()).unwrap().unwrap();
        assert_eq!(read, receipt("beta", true));
    }

    #[test]
    fn given_the_receipt_the_install_script_writes_when_reading_it_then_it_is_not_pinned_unless_it_says()
     {
        let directory = tempfile::tempdir().unwrap();
        fs::write(
            directory.path().join(FILE_NAME),
            r#"{"console_url":"https://console.tracel.ai/api","release_channel":"stable"}"#,
        )
        .unwrap();

        let read = Receipt::read(directory.path()).unwrap().unwrap();

        assert!(!read.pinned);
    }

    #[cfg(unix)]
    #[test]
    fn given_a_receipt_with_a_mode_of_its_own_when_committing_another_then_it_keeps_it() {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir_in(directory.path()).unwrap();
        let path = directory.path().join(FILE_NAME);
        fs::write(&path, "{}").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();

        receipt("stable", false)
            .stage(staging.path(), directory.path())
            .unwrap()
            .commit()
            .unwrap();

        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o640);
    }

    #[rstest]
    #[case::not_json("not json")]
    #[case::unknown_channel(
        r#"{"console_url":"https://console.tracel.ai/api","release_channel":"a b"}"#
    )]
    fn given_a_receipt_that_cannot_be_read_when_reading_it_then_the_install_command_repairs_it(
        #[case] text: &str,
    ) {
        let directory = tempfile::tempdir().unwrap();
        fs::write(directory.path().join(FILE_NAME), text).unwrap();

        let error = Receipt::read(directory.path()).unwrap_err();

        assert_eq!(classify(&error), ErrorKind::Internal);
        assert!(error.to_string().contains(FILE_NAME), "{error}");
    }
}
