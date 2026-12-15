use std::io::Write;
use std::path::{Path, PathBuf};

use tempfile::NamedTempFile;

use crate::error::{CliError, ErrorKind};

/// A file that only the user can read, made ready beside its destination so that writing it
/// cannot fail for want of a place, and that leaves nothing behind when it is dropped before
/// it is written.
#[derive(Debug)]
pub struct PrivateFile {
    path: PathBuf,
    staged: NamedTempFile,
    replace: bool,
}

impl PrivateFile {
    /// Make ready a file to write at `path`, which must not exist unless `replace`.
    pub fn stage(path: PathBuf, replace: bool) -> Result<Self, CliError> {
        refuse_what_is_in_the_way(&path, replace)?;
        let folder = folder_of(&path);
        let staged = NamedTempFile::new_in(folder).map_err(|error| {
            CliError::new(
                ErrorKind::Usage,
                format!(
                    "Can't create a file in '{}': {}",
                    folder.display(),
                    error.kind()
                ),
            )
        })?;
        Ok(Self {
            path,
            staged,
            replace,
        })
    }

    /// Write `text` as the file and return its path.
    pub fn write(mut self, text: &str) -> std::io::Result<PathBuf> {
        self.staged.write_all(text.as_bytes())?;
        self.staged.flush()?;
        match self.replace {
            true => self
                .staged
                .persist(&self.path)
                .map_err(|error| error.error)?,
            false => self
                .staged
                .persist_noclobber(&self.path)
                .map_err(|error| error.error)?,
        };
        Ok(self.path)
    }
}

fn folder_of(path: &Path) -> &Path {
    path.parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

fn refuse_what_is_in_the_way(path: &Path, replace: bool) -> Result<(), CliError> {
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
    if !replace && path.symlink_metadata().is_ok() {
        return Err(CliError::new(
            ErrorKind::Conflict,
            format!("'{}' already exists.", path.display()),
        )
        .with_hint("Pass --force to replace it."));
    }
    Ok(())
}
