//! Releases signed with a key made for the tests, whose public half sits in
//! `tests/fixtures/release` beside the archives and their signatures.

use std::fs;
use std::path::{Path, PathBuf};

use minisign_verify::PublicKey;
use sha2::{Digest, Sha256};

use super::announced::{ArchiveListing, Release};
use super::channel::ReleaseChannel;
use super::platform::{Arch, Os, Platform};
use super::product::Product;

pub fn path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/release")
        .join(name)
}

/// A product of the Tracel CLI that trusts the key in the file `key`.
pub fn product_trusting(key: &str) -> Product {
    let key = PublicKey::from_file(path(key)).unwrap();
    Product::new("tracel-cli", "tracel", vec![key])
}

/// A product of the Tracel CLI that trusts the key the fixtures are signed with.
pub fn product() -> Product {
    product_trusting("release-test-key.pub")
}

pub fn platform(os: Os) -> Platform {
    Platform {
        os,
        arch: Arch::X86_64,
    }
}

/// The listing of the fixture archive `archive`, which is version 0.8.0 for `os`, as the
/// Tracel Console would make it.
pub fn listing(archive: &str, os: Os) -> ArchiveListing {
    let bytes = fs::read(path(archive)).unwrap();
    let signature = fs::read_to_string(path(&format!("{archive}.minisig"))).unwrap();
    ArchiveListing {
        version: "v0.8.0".to_string(),
        os: os.name().to_string(),
        arch: Arch::X86_64.name().to_string(),
        sha256: Some(format!("{:x}", Sha256::digest(bytes))),
        signature: Some(signature),
    }
}

/// The Linux release 0.8.0 of the stable channel, which contains a script that says it is
/// `tracel 0.8.0`.
pub fn linux_release() -> Release {
    linux_release_labelled("0.8.0")
}

/// The Linux release of the stable channel announced as `version`, though its archive is
/// that of 0.8.0: only its announcement was changed, so the archive no longer passes
/// [`Release::check`].
pub fn linux_release_labelled(version: &str) -> Release {
    let mut listing = listing("tracel-cli-x86_64-linux.tar.gz", Os::Linux);
    listing.version = format!("v{version}");
    listing.signature = listing
        .signature
        .map(|signature| signature.replace("version=v0.8.0", &format!("version=v{version}")));
    Release::announced(
        &product(),
        &ReleaseChannel::stable(),
        platform(Os::Linux),
        None,
        &[listing],
    )
    .unwrap()
}
