use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use anyhow::Context;
use flate2::read::GzDecoder;

use super::platform::ArchiveFormat;

/// Copy the program called `name`, wherever the archive keeps it, to the file `to`, and make
/// it runnable. Nothing else of the archive is written, and no name in it decides where.
pub fn extract_executable(
    archive: &Path,
    format: ArchiveFormat,
    name: &str,
    to: &Path,
) -> anyhow::Result<()> {
    let file =
        File::open(archive).with_context(|| format!("Can't read '{}'", archive.display()))?;
    let found = match format {
        ArchiveFormat::TarGz => copy_from_tar(GzDecoder::new(file), name, to),
        ArchiveFormat::Zip => copy_from_zip(file, name, to),
    }
    .context("Can't unpack the release")?;
    anyhow::ensure!(found, "The release holds no '{name}'");
    make_runnable(to)
}

fn copy_from_tar(archive: impl Read, name: &str, to: &Path) -> anyhow::Result<bool> {
    for entry in tar::Archive::new(archive).entries()? {
        let mut entry = entry?;
        let named = entry.path()?.file_name().is_some_and(|file| file == name);
        if named && entry.header().entry_type().is_file() {
            io::copy(&mut entry, &mut File::create(to)?)?;
            return Ok(true);
        }
    }
    Ok(false)
}

fn copy_from_zip(archive: File, name: &str, to: &Path) -> anyhow::Result<bool> {
    let mut archive = zip::ZipArchive::new(archive)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let named = entry.name().is_ok_and(|path| {
            Path::new(path.as_ref())
                .file_name()
                .is_some_and(|file| file == name)
        });
        if named && entry.is_file() {
            io::copy(&mut entry, &mut File::create(to)?)?;
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(unix)]
fn make_runnable(executable: &Path) -> anyhow::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    std::fs::set_permissions(executable, std::fs::Permissions::from_mode(0o755))
        .with_context(|| format!("Can't make '{}' runnable", executable.display()))
}

#[cfg(not(unix))]
fn make_runnable(_: &Path) -> anyhow::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::transfer::release::fixtures::path as fixture;

    #[test]
    fn given_a_tar_archive_when_extracting_its_program_then_the_file_is_copied_out_of_its_folder() {
        let directory = tempfile::tempdir().unwrap();
        let to = directory.path().join("tracel");

        extract_executable(
            &fixture("tracel-cli-x86_64-linux.tar.gz"),
            ArchiveFormat::TarGz,
            "tracel",
            &to,
        )
        .unwrap();

        assert_eq!(
            fs::read_to_string(&to).unwrap(),
            "#!/bin/sh\necho \"tracel 0.8.0\"\n"
        );
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }

    #[test]
    fn given_a_zip_archive_when_extracting_its_program_then_the_file_is_copied_out() {
        let directory = tempfile::tempdir().unwrap();
        let to = directory.path().join("tracel.exe");

        extract_executable(
            &fixture("tracel-cli-x86_64-windows.zip"),
            ArchiveFormat::Zip,
            "tracel.exe",
            &to,
        )
        .unwrap();

        assert!(to.is_file());
    }

    #[cfg(unix)]
    #[test]
    fn given_a_program_without_the_right_to_run_when_extracting_it_then_it_can_run() {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().unwrap();
        let to = directory.path().join("tracel");

        extract_executable(
            &fixture("tracel-cli-x86_64-linux.tar.gz"),
            ArchiveFormat::TarGz,
            "tracel",
            &to,
        )
        .unwrap();

        assert_eq!(
            fs::metadata(&to).unwrap().permissions().mode() & 0o777,
            0o755
        );
    }

    #[test]
    fn given_an_archive_without_the_program_when_extracting_it_then_it_fails_and_writes_nothing() {
        let directory = tempfile::tempdir().unwrap();
        let to = directory.path().join("other");

        let error = extract_executable(
            &fixture("tracel-cli-x86_64-linux.tar.gz"),
            ArchiveFormat::TarGz,
            "other",
            &to,
        )
        .unwrap_err();

        assert!(error.to_string().contains("'other'"), "{error}");
        assert!(!to.exists());
    }
}
