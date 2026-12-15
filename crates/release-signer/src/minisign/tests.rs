use std::fs;

use tempfile::TempDir;

use crate::test_support::{LocalKeySigner, key_id, minisign_accepts};

use super::*;

const ARCHIVE: &[u8] = b"the bytes of an archive";
const TRUSTED_COMMENT: &str = "product=tracel-cli version=v0.0.1";

struct SignedArchive {
    directory: TempDir,
}

impl SignedArchive {
    fn new() -> Self {
        let directory = TempDir::new().unwrap();
        let signature = MinisignSigner::new(LocalKeySigner::new(), key_id())
            .sign(ARCHIVE, TRUSTED_COMMENT)
            .unwrap();
        fs::write(directory.path().join("archive"), ARCHIVE).unwrap();
        fs::write(directory.path().join("archive.minisig"), signature).unwrap();

        Self { directory }
    }

    fn accepted_by_minisign(&self) -> bool {
        minisign_accepts(
            &self.directory.path().join("archive"),
            &self.directory.path().join("archive.minisig"),
        )
    }
}

#[test]
fn given_a_signed_archive_when_minisign_verifies_it_then_it_accepts_it() {
    let signed = SignedArchive::new();

    let accepted = signed.accepted_by_minisign();

    assert!(accepted);
}

#[test]
fn given_a_signed_archive_when_a_byte_changes_then_minisign_refuses_it() {
    let signed = SignedArchive::new();
    fs::write(
        signed.directory.path().join("archive"),
        b"the bytes of an archivf",
    )
    .unwrap();

    let accepted = signed.accepted_by_minisign();

    assert!(!accepted);
}

#[test]
fn given_a_signed_archive_when_the_trusted_comment_changes_then_minisign_refuses_it() {
    let signed = SignedArchive::new();
    let path = signed.directory.path().join("archive.minisig");
    let edited = fs::read_to_string(&path)
        .unwrap()
        .replace("v0.0.1", "v0.0.2");
    fs::write(&path, edited).unwrap();

    let accepted = signed.accepted_by_minisign();

    assert!(!accepted);
}
