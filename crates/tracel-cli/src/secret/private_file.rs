use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use tempfile::{NamedTempFile, TempPath};

use crate::error::{CliError, ErrorKind};

/// A file that only the user can read, made ready at its destination so that every way the
/// destination can fail shows before the secret exists, and that leaves nothing behind when it
/// is dropped before it is written. A destination that already exists, and is to be replaced,
/// is made ready beside it instead and put in its place when written.
#[derive(Debug)]
pub struct PrivateFile {
    path: PathBuf,
    held: NamedTempFile,
    at_destination: bool,
}

impl PrivateFile {
    /// Make ready a file to write at `path`, which must not exist unless `replace`.
    pub fn stage(path: PathBuf, replace: bool) -> Result<Self, CliError> {
        refuse_what_is_in_the_way(&path)?;
        match create_new(&path) {
            Ok(file) => Self::reserved(file, path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists && replace => {
                Self::beside(path)
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Err(CliError::new(
                ErrorKind::Conflict,
                format!("'{}' already exists.", path.display()),
            )
            .with_hint("Pass --force to replace it.")),
            Err(error) => Err(cannot_create(&path, &error)),
        }
    }

    fn reserved(file: File, path: PathBuf) -> Result<Self, CliError> {
        match TempPath::try_from_path(path.clone()) {
            Ok(guard) => Ok(Self {
                held: NamedTempFile::from_parts(file, guard),
                path,
                at_destination: true,
            }),
            Err(error) => {
                let _ = std::fs::remove_file(&path);
                Err(cannot_create(&path, &error))
            }
        }
    }

    fn beside(path: PathBuf) -> Result<Self, CliError> {
        let folder = folder_of(&path);
        let held = NamedTempFile::new_in(folder).map_err(|error| cannot_create(folder, &error))?;
        Ok(Self {
            path,
            held,
            at_destination: false,
        })
    }

    /// Write `text` and a line break as the file, and return its path.
    pub fn write_line(mut self, text: &str) -> io::Result<PathBuf> {
        writeln!(self.held, "{text}")?;
        self.held.flush()?;
        match self.at_destination {
            true => {
                self.held.keep().map_err(|error| error.error)?;
            }
            false => {
                self.held.persist(&self.path).map_err(|error| error.error)?;
            }
        };
        Ok(self.path)
    }
}

fn create_new(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

fn folder_of(path: &Path) -> &Path {
    path.parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

fn refuse_what_is_in_the_way(path: &Path) -> Result<(), CliError> {
    if path.is_dir() {
        return Err(CliError::new(
            ErrorKind::Usage,
            format!("'{}' is a folder, not a file.", path.display()),
        ));
    }
    if !folder_of(path).is_dir() {
        return Err(CliError::new(
            ErrorKind::Usage,
            format!("The folder '{}' doesn't exist.", folder_of(path).display()),
        ));
    }
    Ok(())
}

fn cannot_create(place: &Path, error: &io::Error) -> CliError {
    CliError::new(
        ErrorKind::Usage,
        format!(
            "Can't create a file at '{}': {}",
            place.display(),
            error.kind()
        ),
    )
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::a_bare_name("key.txt", ".")]
    #[case::in_a_folder("keys/key.txt", "keys")]
    #[case::in_the_root("/key.txt", "/")]
    fn given_a_path_when_asking_for_its_folder_then_a_bare_name_is_in_the_current_one(
        #[case] path: &str,
        #[case] expected: &str,
    ) {
        assert_eq!(folder_of(Path::new(path)), Path::new(expected));
    }
}
