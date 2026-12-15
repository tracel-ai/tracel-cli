use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::key_id::KeyId;
use crate::minisign::MinisignSigner;
use crate::platform::Platform;
use crate::signer::{Signer, SignerError};
use crate::version::ReleaseVersion;

const PRODUCT: &str = "tracel-cli";
const SIGNATURE_EXTENSION: &str = ".minisig";

pub struct ReleaseSigner<S> {
    minisign: MinisignSigner<S>,
}

#[derive(Debug, thiserror::Error)]
pub enum ReleaseError {
    #[error("cannot read the archive {}", path.display())]
    Archive { path: PathBuf, source: io::Error },
    #[error(transparent)]
    Signing(#[from] SignerError),
    #[error("cannot write the signature {}", path.display())]
    Signature { path: PathBuf, source: io::Error },
}

struct Archive {
    platform: Platform,
    path: PathBuf,
    bytes: Vec<u8>,
}

struct SignatureFile {
    path: PathBuf,
    text: String,
}

impl<S: Signer> ReleaseSigner<S> {
    pub fn new(signer: S, key_id: KeyId) -> Self {
        Self {
            minisign: MinisignSigner::new(signer, key_id),
        }
    }

    pub fn sign(
        &self,
        directory: &Path,
        version: &ReleaseVersion,
    ) -> Result<Vec<PathBuf>, ReleaseError> {
        let archives = read_archives(directory)?;
        let signatures = archives
            .iter()
            .map(|archive| self.sign_archive(archive, version))
            .collect::<Result<Vec<_>, _>>()?;

        signatures.iter().map(write_signature).collect()
    }

    fn sign_archive(
        &self,
        archive: &Archive,
        version: &ReleaseVersion,
    ) -> Result<SignatureFile, ReleaseError> {
        let trusted_comment = trusted_comment(archive, version);
        let text = self.minisign.sign(&archive.bytes, &trusted_comment)?;

        Ok(SignatureFile {
            path: signature_path(&archive.path),
            text,
        })
    }
}

fn archive_name(platform: &Platform) -> String {
    format!(
        "{PRODUCT}-{}-{}.{}",
        platform.arch,
        platform.os,
        platform.os.archive_extension()
    )
}

fn read_archives(directory: &Path) -> Result<Vec<Archive>, ReleaseError> {
    Platform::ALL
        .into_iter()
        .map(|platform| {
            let path = directory.join(archive_name(&platform));
            let bytes = fs::read(&path).map_err(|source| ReleaseError::Archive {
                path: path.clone(),
                source,
            })?;

            Ok(Archive {
                platform,
                path,
                bytes,
            })
        })
        .collect()
}

fn trusted_comment(archive: &Archive, version: &ReleaseVersion) -> String {
    format!(
        "product={PRODUCT} version={version} os={} arch={} sha256={:x}",
        archive.platform.os,
        archive.platform.arch,
        Sha256::digest(&archive.bytes)
    )
}

fn signature_path(archive: &Path) -> PathBuf {
    let mut path = OsString::from(archive);
    path.push(SIGNATURE_EXTENSION);

    PathBuf::from(path)
}

fn write_signature(signature: &SignatureFile) -> Result<PathBuf, ReleaseError> {
    fs::write(&signature.path, &signature.text).map_err(|source| ReleaseError::Signature {
        path: signature.path.clone(),
        source,
    })?;

    Ok(signature.path.clone())
}

#[cfg(test)]
mod signing_tests;

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use crate::platform::{Architecture, OperatingSystem};

    use super::*;

    #[rstest]
    #[case::linux(
        OperatingSystem::Linux,
        Architecture::X86_64,
        "tracel-cli-x86_64-linux.tar.gz"
    )]
    #[case::macos(
        OperatingSystem::MacOs,
        Architecture::Arm64,
        "tracel-cli-arm64-macos.tar.gz"
    )]
    #[case::windows(
        OperatingSystem::Windows,
        Architecture::Arm64,
        "tracel-cli-arm64-windows.zip"
    )]
    fn given_a_platform_when_naming_its_archive_then_the_name_is_the_one_console_expects(
        #[case] os: OperatingSystem,
        #[case] arch: Architecture,
        #[case] expected: &str,
    ) {
        let name = archive_name(&Platform { os, arch });

        assert_eq!(name, expected);
    }
}
