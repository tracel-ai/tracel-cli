use std::fmt::Display;
use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

use anyhow::Context;
use minisign_verify::{PublicKey, Signature, StreamVerifier};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::channel::ReleaseChannel;
use super::platform::Platform;
use super::product::Product;
use super::version::Version;
use crate::error::{CliError, ErrorKind};

/// An archive of a release, as the Tracel Console lists it.
#[derive(Debug, Deserialize)]
pub struct ArchiveListing {
    pub version: String,
    pub os: String,
    pub arch: String,
    pub sha256: Option<String>,
    pub signature: Option<String>,
}

/// What a release has to show to be believed.
enum Proof {
    Checksum,
    Signed {
        signature: Box<Signature>,
        keys: Vec<PublicKey>,
    },
}

/// The archive of one release on one platform that the Tracel Console offers, and what the
/// archive has to be: nothing is installed from one until [`check`](Self::check) accepts it.
pub struct Release {
    pub version: Version,
    pub channel: ReleaseChannel,
    pub platform: Platform,
    sha256: String,
    proof: Proof,
}

impl Release {
    /// Read the archive `platform` has among `listings`, which are those of `channel`, and
    /// refuse it unless it is the `wanted` version, when there is one, and its signature is
    /// for this very release.
    pub fn announced(
        product: &Product,
        channel: &ReleaseChannel,
        platform: Platform,
        wanted: Option<&Version>,
        listings: &[ArchiveListing],
    ) -> Result<Self, CliError> {
        let listing = listing_for(listings, platform).ok_or_else(|| {
            CliError::new(
                ErrorKind::NotFound,
                format!(
                    "The {channel} channel has no release for {} {}.",
                    platform.os.name(),
                    platform.arch.name()
                ),
            )
        })?;
        let version: Version = listing
            .version
            .parse()
            .map_err(|_| untrusted(format!("it is the version '{}'", listing.version)))?;
        match wanted {
            Some(wanted) if *wanted != version => Err(untrusted(format!(
                "the Tracel Console offered {version} when {wanted} was asked for"
            ))),
            _ => Self::signed_as_announced(product, channel, platform, version, listing),
        }
    }

    fn signed_as_announced(
        product: &Product,
        channel: &ReleaseChannel,
        platform: Platform,
        version: Version,
        listing: &ArchiveListing,
    ) -> Result<Self, CliError> {
        let sha256 = listing
            .sha256
            .clone()
            .ok_or_else(|| untrusted("the Tracel Console announces no SHA-256 for it"))?;
        let named = format!(
            "product={} version={} os={} arch={} sha256={sha256}",
            product.slug(),
            version.tag(),
            platform.os.name(),
            platform.arch.name()
        );
        let proof = Proof::announced(product.keys(), &named, listing.signature.as_deref())?;
        Ok(Self {
            version,
            channel: channel.clone(),
            platform,
            sha256,
            proof,
        })
    }

    /// Whether the product signs its releases, so that [`check`](Self::check) verifies a
    /// signature and not only a SHA-256.
    pub fn is_signed(&self) -> bool {
        matches!(self.proof, Proof::Signed { .. })
    }

    /// Accept `archive` only if it is this release: its SHA-256 is the announced one and,
    /// when the product is signed, one of the product's keys signed its bytes together with
    /// the line that names the release. It fails `UNTRUSTED_RELEASE` otherwise.
    pub fn check(&self, archive: &Path) -> anyhow::Result<()> {
        let mut file =
            File::open(archive).with_context(|| format!("Can't read '{}'", archive.display()))?;
        let mut checking = Checking {
            sha256: Sha256::new(),
            signature: self.proof.verifier()?,
        };
        io::copy(&mut file, &mut checking)
            .with_context(|| format!("Can't read '{}'", archive.display()))?;
        checking.finish(&self.sha256).map_err(Into::into)
    }
}

impl Proof {
    fn announced(
        keys: &[PublicKey],
        named: &str,
        signature: Option<&str>,
    ) -> Result<Self, CliError> {
        if keys.is_empty() {
            return Ok(Self::Checksum);
        }
        let text = signature.ok_or_else(|| untrusted("the Tracel Console offers no signature"))?;
        let signature =
            Signature::decode(text).map_err(|_| untrusted("its signature can't be read"))?;
        match signature.trusted_comment() == named {
            true => Ok(Self::Signed {
                signature: Box::new(signature),
                keys: keys.to_vec(),
            }),
            false => Err(untrusted("its signature is for another release")),
        }
    }

    fn verifier(&self) -> Result<Option<StreamVerifier<'_>>, CliError> {
        match self {
            Self::Checksum => Ok(None),
            Self::Signed { signature, keys } => verifier_of(keys, signature).map(Some),
        }
    }
}

/// The first of `keys` that `signature` names, since a signature carries only the id of its
/// key.
fn verifier_of<'a>(
    keys: &'a [PublicKey],
    signature: &'a Signature,
) -> Result<StreamVerifier<'a>, CliError> {
    use minisign_verify::Error;

    keys.iter()
        .map(|key| key.verify_stream(signature))
        .find(|result| !matches!(result, Err(Error::UnexpectedKeyId)))
        .unwrap_or(Err(Error::UnexpectedKeyId))
        .map_err(|error| untrusted(refusal(&error)))
}

fn refusal(error: &minisign_verify::Error) -> String {
    use minisign_verify::Error;

    match error {
        Error::UnexpectedKeyId => "it is signed with a key this tracel doesn't trust".to_string(),
        Error::InvalidSignature => "its signature doesn't match the archive".to_string(),
        Error::UnexpectedAlgorithm | Error::UnsupportedAlgorithm | Error::UnsupportedLegacyMode => {
            "it is signed in a way this tracel doesn't accept".to_string()
        }
        error => error.to_string(),
    }
}

fn listing_for(listings: &[ArchiveListing], platform: Platform) -> Option<&ArchiveListing> {
    listings
        .iter()
        .find(|listing| listing.os == platform.os.name() && listing.arch == platform.arch.name())
}

fn untrusted(reason: impl Display) -> CliError {
    CliError::new(
        ErrorKind::UntrustedRelease,
        format!("This release can't be trusted: {reason}"),
    )
}

/// Reads an archive once for its SHA-256 and its signature.
struct Checking<'a> {
    sha256: Sha256,
    signature: Option<StreamVerifier<'a>>,
}

impl Checking<'_> {
    fn finish(self, announced: &str) -> Result<(), CliError> {
        let sha256 = format!("{:x}", self.sha256.finalize());
        if sha256 != announced {
            return Err(untrusted("the archive is not the one it announces"));
        }
        self.signature
            .map(|mut verifier| verifier.finalize())
            .transpose()
            .map(|_| ())
            .map_err(|error| untrusted(refusal(&error)))
    }
}

impl Write for Checking<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.sha256.update(bytes);
        if let Some(signature) = &mut self.signature {
            signature.update(bytes);
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use rstest::rstest;

    use super::*;
    use crate::error::classify;
    use crate::transfer::release::fixtures::{
        listing, path as fixture, platform, product, product_trusting,
    };
    use crate::transfer::release::platform::Os;

    fn linux() -> Platform {
        platform(Os::Linux)
    }

    fn linux_listing() -> ArchiveListing {
        listing("tracel-cli-x86_64-linux.tar.gz", Os::Linux)
    }

    fn announce(
        product: &Product,
        wanted: Option<&Version>,
        listing: ArchiveListing,
    ) -> Result<Release, CliError> {
        Release::announced(
            product,
            &ReleaseChannel::stable(),
            linux(),
            wanted,
            &[listing],
        )
    }

    #[test]
    fn given_an_archive_signed_for_this_release_when_checking_it_then_it_is_accepted() {
        let release = announce(&product(), None, linux_listing()).unwrap();

        let checked = release.check(&fixture("tracel-cli-x86_64-linux.tar.gz"));

        assert!(checked.is_ok(), "{checked:?}");
    }

    #[test]
    fn given_the_windows_archive_when_announcing_it_for_windows_then_it_is_accepted() {
        let listing = listing("tracel-cli-x86_64-windows.zip", Os::Windows);

        let release = Release::announced(
            &product(),
            &ReleaseChannel::stable(),
            platform(Os::Windows),
            None,
            &[listing],
        )
        .unwrap();

        assert_eq!(release.version.to_string(), "0.8.0");
        assert!(
            release
                .check(&fixture("tracel-cli-x86_64-windows.zip"))
                .is_ok()
        );
    }

    #[rstest]
    #[case::another_version(|listing: &mut ArchiveListing| listing.version = "v0.9.0".to_string())]
    #[case::another_archive(|listing: &mut ArchiveListing| listing.sha256 = Some("0".repeat(64)))]
    #[case::signed_for_another_platform(|listing: &mut ArchiveListing| {
        let windows = fixture("tracel-cli-x86_64-windows.zip.minisig");
        listing.signature = Some(fs::read_to_string(windows).unwrap());
    })]
    #[case::no_signature(|listing: &mut ArchiveListing| listing.signature = None)]
    #[case::no_sha256(|listing: &mut ArchiveListing| listing.sha256 = None)]
    #[case::unreadable_signature(|listing: &mut ArchiveListing| listing.signature = Some("nonsense".to_string()))]
    fn given_a_listing_its_signature_does_not_describe_when_announcing_it_then_it_is_untrusted(
        #[case] change: fn(&mut ArchiveListing),
    ) {
        let mut listing = linux_listing();
        change(&mut listing);

        let error = announce(&product(), None, listing).err().unwrap();

        assert_eq!(error.kind, ErrorKind::UntrustedRelease);
    }

    #[test]
    fn given_a_version_that_was_not_asked_for_when_announcing_it_then_it_is_untrusted() {
        let wanted: Version = "0.7.0".parse().unwrap();

        let error = announce(&product(), Some(&wanted), linux_listing())
            .err()
            .unwrap();

        assert_eq!(error.kind, ErrorKind::UntrustedRelease);
    }

    #[test]
    fn given_the_version_asked_for_when_announcing_it_then_it_is_offered() {
        let wanted: Version = "v0.8.0".parse().unwrap();

        let release = announce(&product(), Some(&wanted), linux_listing()).unwrap();

        assert_eq!(release.version, wanted);
    }

    #[test]
    fn given_listings_of_other_platforms_only_when_announcing_it_then_nothing_is_published_for_this_one()
     {
        let windows = listing("tracel-cli-x86_64-windows.zip", Os::Windows);

        let error = announce(&product(), None, windows).err().unwrap();

        assert_eq!(error.kind, ErrorKind::NotFound);
    }

    #[test]
    fn given_a_key_the_cli_does_not_trust_when_checking_an_archive_then_it_is_untrusted() {
        let release = announce(
            &product_trusting("another-test-key.pub"),
            None,
            linux_listing(),
        )
        .unwrap();

        let error = release
            .check(&fixture("tracel-cli-x86_64-linux.tar.gz"))
            .unwrap_err();

        assert_eq!(classify(&error), ErrorKind::UntrustedRelease);
    }

    #[test]
    fn given_an_archive_changed_after_it_was_signed_when_checking_it_then_it_is_untrusted() {
        let directory = tempfile::tempdir().unwrap();
        let archive = directory.path().join("archive");
        let mut bytes = fs::read(fixture("tracel-cli-x86_64-linux.tar.gz")).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        fs::write(&archive, bytes).unwrap();
        let release = announce(&product(), None, linux_listing()).unwrap();

        let error = release.check(&archive).unwrap_err();

        assert_eq!(classify(&error), ErrorKind::UntrustedRelease);
    }

    #[test]
    fn given_a_line_naming_another_release_when_the_archive_was_signed_without_it_then_it_is_untrusted()
     {
        let mut listing = linux_listing();
        listing.version = "v0.9.0".to_string();
        listing.signature = listing
            .signature
            .map(|signature| signature.replace("version=v0.8.0", "version=v0.9.0"));
        let release = announce(&product(), None, listing).unwrap();

        let error = release
            .check(&fixture("tracel-cli-x86_64-linux.tar.gz"))
            .unwrap_err();

        assert_eq!(classify(&error), ErrorKind::UntrustedRelease);
    }

    #[test]
    fn given_a_product_with_no_key_when_checking_an_archive_then_only_its_sha256_decides() {
        let unsigned = Product::new("tracel-cli", "tracel", Vec::new());
        let mut listing = linux_listing();
        listing.signature = None;
        let release = announce(&unsigned, None, listing).unwrap();
        let directory = tempfile::tempdir().unwrap();
        let altered = directory.path().join("altered");
        fs::write(&altered, b"not the archive").unwrap();

        let accepted = release.check(&fixture("tracel-cli-x86_64-linux.tar.gz"));
        let refused = release.check(&altered).unwrap_err();

        assert!(accepted.is_ok(), "{accepted:?}");
        assert_eq!(classify(&refused), ErrorKind::UntrustedRelease);
    }
}
