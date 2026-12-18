use std::path::PathBuf;

use clap::Args;
use serde::Serialize;
use tracel_client::console::artifact::response::ArtifactResponse;

use super::resource::artifact;
use super::select::find_artifact;
use crate::command::{Command, Effect, Project};
use crate::console::ProjectConsole;
use crate::context::CliContext;
use crate::error::CliError;
use crate::transfer::{
    DownloadFile, DownloadResult, download_files, require_directory, require_plain_name,
};
use crate::ui::{FlowResult, Layout, size};

/// Download an artifact by name or id
///
/// The artifact is found by its id, then by a name only one artifact of the experiment has; a
/// name that several share fails with `CONFLICT`, and the hint lists their ids. The files go
/// into `./<artifact>`, which fails with `USAGE` unless the artifact's name is a plain file
/// name, or into `--directory`. A `--directory` that isn't a directory fails with `USAGE`
/// before the Tracel Console is asked anything.
#[derive(Args, Debug)]
pub struct PullArtifact {
    /// Experiment number
    #[arg(value_parser = clap::value_parser!(i32).range(1..))]
    pub experiment: i32,
    /// Artifact name or id
    #[arg(value_name = "NAME|ID", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub artifact: String,
    /// Download into this directory
    #[arg(short, long, value_name = "DIR")]
    pub directory: Option<PathBuf>,
    /// Overwrite existing files
    #[arg(long)]
    pub force: bool,
}

/// What downloading an artifact left on this machine.
#[derive(Serialize)]
pub struct ArtifactPulled {
    pub experiment: i32,
    pub artifact: ArtifactResponse,
    pub directory: PathBuf,
    pub files: Vec<DownloadResult>,
    pub bytes: u64,
}

impl Command for PullArtifact {
    const NAME: &'static str = "pull";
    const EFFECT: Effect = Effect::Write;
    const RETURNS: &'static str = "The `experiment` and the `artifact` pulled, the `directory` they went into, the `files` and their total `bytes`.";
    type Scope = Project;
    type Output = FlowResult<ArtifactPulled>;

    fn layout(&self) -> Layout {
        Layout::flow(format!(
            "Download artifact '{}' of experiment {}",
            self.artifact, self.experiment
        ))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        self.directory
            .as_deref()
            .map_or(Ok(()), require_directory)?;
        let console = project.connect(context)?;
        let artifact = find_artifact(&console, context, self.experiment, &self.artifact)?;
        let directory = match self.directory {
            Some(directory) => directory,
            None => default_directory(&artifact.name)?,
        };
        let files = presigned_files(&console, self.experiment, &artifact)?;
        let files = download_files(context.terminal(), &directory, &files, self.force)?;
        let bytes = files.iter().map(|file| file.bytes).sum();
        let summary = format!(
            "Downloaded artifact '{}' ({}) to {}.",
            artifact.name,
            size(bytes),
            directory.display()
        );
        let downloaded = ArtifactPulled {
            experiment: self.experiment,
            artifact,
            directory,
            files,
            bytes,
        };
        Ok(FlowResult::new(downloaded, summary))
    }
}

/// Where a download goes when the user chose no directory: one named after the artifact.
fn default_directory(artifact_name: &str) -> Result<PathBuf, CliError> {
    require_plain_name("Artifact name", artifact_name)?;
    Ok(PathBuf::from(format!("./{artifact_name}")))
}

/// The files of `artifact`, with where to download each and what to check it against. The
/// experiment was just found, so only an answer with the artifact's own code, or its
/// experiment's, says something is missing: a 404 without a code stays as it is.
fn presigned_files(
    console: &ProjectConsole<'_>,
    experiment_num: i32,
    artifact_found: &ArtifactResponse,
) -> anyhow::Result<Vec<DownloadFile>> {
    let response = console.ask_about(
        artifact(experiment_num, &artifact_found.name),
        |client, project| {
            client.presign_artifact_download(
                &project.namespace,
                &project.name,
                experiment_num,
                &artifact_found.id,
            )
        },
    )?;
    Ok(response
        .files
        .into_iter()
        .map(|file| {
            let listed = artifact_found
                .manifest
                .files
                .iter()
                .find(|listed| listed.rel_path == file.rel_path);
            DownloadFile {
                rel_path: file.rel_path,
                url: file.url,
                size_bytes: listed.map(|listed| listed.size_bytes),
                checksum: listed.map(|listed| listed.checksum.clone()),
            }
        })
        .collect())
}
