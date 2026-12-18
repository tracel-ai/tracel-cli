use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use clap::Args;
use serde::Serialize;
use uuid::Uuid;

use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::commands::metabolic::id;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::transfer::require_directory;
use crate::ui::{FlowResult, Layout, size};

/// Download a tuning's tunes, as a SQLite database
///
/// Writes `tunes-<TUNING>.sqlite` in the current directory, or in --directory. A file that is
/// already there fails with `CONFLICT`, unless --force replaces it. A tuning that
/// `tunings list` doesn't show fails with `NOT_FOUND`.
#[derive(Args, Debug)]
pub struct PullTuning {
    /// Tuning id
    #[arg(value_name = "TUNING", value_parser = id::tuning)]
    pub tuning: Uuid,
    /// Write into this directory
    #[arg(short, long, value_name = "DIR")]
    pub directory: Option<PathBuf>,
    /// Replace the file if it exists
    #[arg(long)]
    pub force: bool,
}

#[derive(Serialize)]
pub struct TuningPulled {
    pub id: String,
    pub path: PathBuf,
    pub bytes: u64,
}

impl Command for PullTuning {
    const NAME: &'static str = "pull";
    const EFFECT: Effect = Effect::Write;
    const RETURNS: &'static str =
        "The tuning's `id`, the `path` of the database written and its `bytes`.";
    type Scope = Project;
    type Output = FlowResult<TuningPulled>;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Download the tunes of tuning {}", self.tuning))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        if let Some(directory) = &self.directory {
            require_directory(directory)?;
        }
        let path = destination(self.directory.as_deref(), self.tuning);
        let cluster = ProjectCluster::find(project, context)?;
        cluster.require_tuning(&cluster.tunings()?, self.tuning)?;
        let tunes = cluster.download_tuning(self.tuning)?;
        write(&path, &tunes, self.force)?;
        let bytes = tunes.len() as u64;
        let summary = format!("Wrote {} ({}).", path.display(), size(bytes));
        Ok(FlowResult::new(
            TuningPulled {
                id: self.tuning.to_string(),
                path,
                bytes,
            },
            summary,
        ))
    }
}

/// Where the database of tuning `id` is written: in `directory`, else the current one.
fn destination(directory: Option<&Path>, id: Uuid) -> PathBuf {
    directory
        .unwrap_or(Path::new(""))
        .join(format!("tunes-{id}.sqlite"))
}

/// Write `tunes` as the file at `path`, whose folder is made when it isn't there. A file
/// that is there stays unless `replace`.
fn write(path: &Path, tunes: &[u8], replace: bool) -> Result<(), CliError> {
    if let Some(folder) = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
    {
        fs::create_dir_all(folder).map_err(|error| cannot_write(path, &error))?;
    }
    let mut options = OpenOptions::new();
    options.write(true);
    match replace {
        true => options.create(true).truncate(true),
        false => options.create_new(true),
    };
    let mut file = options
        .open(path)
        .map_err(|error| cannot_write(path, &error))?;
    file.write_all(tunes).map_err(|error| {
        let _ = fs::remove_file(path);
        cannot_write(path, &error)
    })
}

fn cannot_write(path: &Path, error: &io::Error) -> CliError {
    match error.kind() {
        io::ErrorKind::AlreadyExists => CliError::new(
            ErrorKind::Conflict,
            format!("'{}' already exists.", path.display()),
        )
        .with_hint("Pass --force to replace it."),
        kind => CliError::new(
            ErrorKind::Usage,
            format!("Can't write '{}': {kind}", path.display()),
        ),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::{ErrorReport, classify};

    #[rstest]
    #[case::here(None, "tunes-3fdc6027-7740-4b82-9e80-b39caf8b3aaa.sqlite")]
    #[case::in_a_directory(
        Some("cache/tunings"),
        "cache/tunings/tunes-3fdc6027-7740-4b82-9e80-b39caf8b3aaa.sqlite"
    )]
    fn given_a_tuning_when_choosing_where_to_write_it_then_it_is_named_for_its_id_in_the_directory_asked_for(
        #[case] directory: Option<&str>,
        #[case] expected: &str,
    ) {
        let path = destination(
            directory.map(Path::new),
            "3fdc6027-7740-4b82-9e80-b39caf8b3aaa".parse().unwrap(),
        );

        assert_eq!(path, Path::new(expected));
    }

    #[test]
    fn given_a_file_that_exists_when_writing_without_replacing_it_then_it_stays_and_the_error_names_the_flag()
     {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tunes.sqlite");
        fs::write(&path, b"old").unwrap();

        let error = write(&path, b"new", false).unwrap_err();

        let error = anyhow::Error::new(error);
        assert_eq!(classify(&error), ErrorKind::Conflict);
        assert_eq!(fs::read(&path).unwrap(), b"old");
        assert!(ErrorReport::new(&error).hint.unwrap().contains("--force"));
    }

    #[test]
    fn given_a_file_that_exists_when_writing_to_replace_it_then_it_holds_the_new_tunes() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tunes.sqlite");
        fs::write(&path, b"old and longer").unwrap();

        write(&path, b"new", true).unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"new");
    }

    #[test]
    fn given_a_folder_that_is_not_there_when_writing_then_it_is_made() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("cache/tunes.sqlite");

        write(&path, b"new", false).unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"new");
    }
}
