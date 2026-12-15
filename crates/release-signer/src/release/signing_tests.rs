use std::fs;

use tempfile::TempDir;

use crate::test_support::{LocalKeySigner, key_id, minisign_accepts};

use super::*;

const SHA256_OF_ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

fn version() -> ReleaseVersion {
    "v0.0.1".parse().unwrap()
}

fn directory_with_archives(content: &[u8]) -> TempDir {
    let directory = TempDir::new().unwrap();
    for platform in Platform::ALL {
        fs::write(directory.path().join(archive_name(&platform)), content).unwrap();
    }

    directory
}

fn signature_files(directory: &TempDir) -> Vec<PathBuf> {
    fs::read_dir(directory.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "minisig")
        })
        .collect()
}

#[test]
fn given_six_archives_when_signed_then_minisign_accepts_each_of_them() {
    let directory = directory_with_archives(b"abc");
    let signer = ReleaseSigner::new(LocalKeySigner::new(), key_id());

    let signatures = signer.sign(directory.path(), &version()).unwrap();

    assert_eq!(signatures.len(), Platform::ALL.len());
    assert!(
        signatures
            .iter()
            .all(|signature| minisign_accepts(&signature.with_extension(""), signature))
    );
}

#[test]
fn given_an_archive_when_signed_then_its_trusted_comment_names_product_version_platform_and_hash() {
    let directory = directory_with_archives(b"abc");
    let signer = ReleaseSigner::new(LocalKeySigner::new(), key_id());

    signer.sign(directory.path(), &version()).unwrap();

    let signature = fs::read_to_string(
        directory
            .path()
            .join("tracel-cli-arm64-windows.zip.minisig"),
    )
    .unwrap();
    assert_eq!(
        signature.lines().nth(2).unwrap(),
        format!(
            "trusted comment: product=tracel-cli version=v0.0.1 os=windows arch=arm64 \
             sha256={SHA256_OF_ABC}"
        )
    );
}

#[test]
fn given_a_missing_archive_when_signed_then_no_signature_is_requested() {
    let directory = directory_with_archives(b"abc");
    fs::remove_file(directory.path().join("tracel-cli-arm64-macos.tar.gz")).unwrap();
    let key = LocalKeySigner::new();
    let calls = key.calls();
    let signer = ReleaseSigner::new(key, key_id());

    let result = signer.sign(directory.path(), &version());

    assert!(matches!(result, Err(ReleaseError::Archive { .. })));
    assert_eq!(calls.get(), 0);
    assert!(signature_files(&directory).is_empty());
}

#[test]
fn given_the_key_refusing_midway_when_signed_then_no_signature_file_is_written() {
    let directory = directory_with_archives(b"abc");
    let signer = ReleaseSigner::new(LocalKeySigner::new().refusing_from_call(7), key_id());

    let result = signer.sign(directory.path(), &version());

    assert!(matches!(result, Err(ReleaseError::Signing(_))));
    assert!(signature_files(&directory).is_empty());
}
