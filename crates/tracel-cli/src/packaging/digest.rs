//! The SHA-256 digests that name a file and a code version.

use std::io::Read;
use std::path::Path;

use anyhow::Context;
use sha2::{Digest, Sha256};

/// Hash a file with SHA-256, and measure it.
pub fn file_sha256_and_size(path: &Path) -> anyhow::Result<(String, u64)> {
    let mut file =
        std::fs::File::open(path).with_context(|| format!("Can't open '{}'", path.display()))?;

    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 1024 * 1024];
    let mut size = 0u64;

    loop {
        let read = file
            .read(&mut buffer)
            .with_context(|| format!("Can't read '{}'", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        size += read as u64;
    }

    Ok((format!("{:x}", hasher.finalize()), size))
}

/// Hash the `name:checksum` lines of `files`, sorted by name, one line per file, with
/// SHA-256.
pub fn manifest_digest<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    let mut lines: Vec<(&str, &str)> = files.into_iter().collect();
    lines.sort_unstable();

    let mut hasher = Sha256::new();
    for (name, checksum) in lines {
        hasher.update(name.as_bytes());
        hasher.update(b":");
        hasher.update(checksum.as_bytes());
        hasher.update(b"\n");
    }
    format!("{:x}", hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_file_when_hashing_it_then_it_has_its_sha256_and_size() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("hello.txt");
        std::fs::write(&path, b"hello world").unwrap();

        let (checksum, size) = file_sha256_and_size(&path).unwrap();

        assert_eq!(size, 11);
        assert_eq!(
            checksum,
            "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9"
        );
    }

    #[test]
    fn given_files_in_any_order_when_digesting_their_manifest_then_it_hashes_their_sorted_lines() {
        let files = [("b.txt", "2"), ("a.txt", "1")];

        let digest = manifest_digest(files);

        assert_eq!(
            digest,
            "13bc76289088ec8bee58cab71493d13ba7ef87dbcf86bf361f84b918cbd0eb2e"
        );
    }
}
