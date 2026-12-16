use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::Context;
use serde::{Deserialize, Serialize};
use url::Url;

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
    /// committing it later is one rename.
    pub fn stage(&self, staging: &Path) -> anyhow::Result<StagedReceipt> {
        let path = staging.join(FILE_NAME);
        let text = serde_json::to_string(self).context("Can't write the install record")?;
        fs::write(&path, format!("{text}\n"))
            .with_context(|| format!("Can't write '{}'", path.display()))?;
        Ok(StagedReceipt { path })
    }
}

impl StagedReceipt {
    /// Replace the receipt of `directory` with this one.
    pub fn commit(self, directory: &Path) -> anyhow::Result<()> {
        let path = directory.join(FILE_NAME);
        fs::rename(&self.path, &path).with_context(|| format!("Can't replace '{}'", path.display()))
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
            .stage(staging.path())
            .unwrap()
            .commit(directory.path())
            .unwrap();

        assert_eq!(Receipt::read(directory.path()).unwrap(), Some(staged));
    }

    #[test]
    fn given_a_receipt_when_committing_another_then_the_new_one_replaces_it() {
        let directory = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir_in(directory.path()).unwrap();
        receipt("stable", false)
            .stage(staging.path())
            .unwrap()
            .commit(directory.path())
            .unwrap();

        receipt("beta", true)
            .stage(staging.path())
            .unwrap()
            .commit(directory.path())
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
