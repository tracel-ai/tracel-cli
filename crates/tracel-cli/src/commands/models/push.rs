use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde_json::Value;
use tracel_artifact::upload::{MultipartUploadFile, MultipartUploadPart};
use tracel_client::console::model::request::RequestModelVersionUploadRequest;
use tracel_client::console::model::response::{
    ModelVersionResponse, RequestModelVersionUploadResponse,
};

use super::collections::CollectionFiler;
use super::metadata::parse_metadata;
use super::model_creator::ModelCreator;
use super::model_files::{build_file_specs, collect_files};
use super::resource::model;
use crate::command::{Command, Effect, Project};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::transfer::upload_files;
use crate::ui::{FlowResult, Layout, counted, size};

/// Upload a directory as a new model version
///
/// Every file under the directory is uploaded, each named by its path from it. A directory
/// that isn't one, or has no file in it, fails with `USAGE` before anything is sent.
///
/// A model that is missing fails with `USAGE` unless `--create` creates it. `--collection` files
/// the model into that collection first, out of the one it was in, and a collection the Tracel
/// Console doesn't have fails before anything is created or uploaded.
#[derive(Args, Debug)]
pub struct PushModel {
    /// Model name
    #[arg(value_name = "MODEL", value_parser = NonEmptyStringValueParser::new())]
    pub model_name: String,
    /// Upload the files in this directory
    #[arg(short, long, value_name = "DIR")]
    pub directory: PathBuf,
    #[command(flatten)]
    pub creator: ModelCreator,
    /// Attach this JSON object to the new version
    #[arg(long, value_name = "JSON", value_parser = parse_metadata)]
    pub metadata: Option<Value>,
    #[command(flatten)]
    pub filer: CollectionFiler,
}

impl Command for PushModel {
    const NAME: &'static str = "push";
    const EFFECT: Effect = Effect::Write;
    const RETURNS: &'static str = "The new version, as the Tracel Console describes it.";
    type Scope = Project;
    type Output = FlowResult<ModelVersionResponse>;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Upload a version of model '{}'", self.model_name))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let files = collect_push_files(&self.directory, context)?;
        let console = project.connect(context)?;
        self.filer.check(&console)?;
        self.creator
            .ensure_model(&console, &self.model_name, context)?;
        self.filer.file(&console, &self.model_name, context)?;

        let spinner = context.terminal().spinner(format!(
            "Reading {}",
            counted(files.len() as u64, ["file", "files"])
        ));
        let file_specs = build_file_specs(&files)?;
        spinner.clear();

        let spinner = context.terminal().spinner("Starting the upload");
        let upload = console.find(model(&self.model_name), |client, project| {
            client.request_model_version_upload(
                &project.namespace,
                &project.name,
                &self.model_name,
                RequestModelVersionUploadRequest {
                    files: file_specs,
                    metadata: self.metadata,
                },
            )
        })?;
        spinner.clear();

        let message = format!(
            "Uploading {}",
            counted(files.len() as u64, ["file", "files"])
        );
        let version_number = upload.version;
        upload_files(context.terminal(), message, &files, &upload_plan(upload))?;

        console.find(model(&self.model_name), |client, project| {
            client.complete_model_version_upload(
                &project.namespace,
                &project.name,
                &self.model_name,
                version_number,
            )
        })?;
        let version = console.find(model(&self.model_name), |client, project| {
            client.get_model_version(
                &project.namespace,
                &project.name,
                &self.model_name,
                version_number,
            )
        })?;
        let summary = format!(
            "Uploaded '{}' v{} ({}).",
            self.model_name,
            version_number,
            size(version.size)
        );
        Ok(FlowResult::new(version, summary))
    }
}

fn collect_push_files(
    directory: &Path,
    context: &CliContext,
) -> anyhow::Result<BTreeMap<String, PathBuf>> {
    let spinner = context.terminal().spinner("Looking for files");
    let files = collect_files(directory)
        .map_err(|error| CliError::new(ErrorKind::Usage, format!("{error:#}")))?;
    spinner.clear();
    Ok(files)
}

/// The URLs the Tracel Console gave for each part of each file.
fn upload_plan(upload: RequestModelVersionUploadResponse) -> Vec<MultipartUploadFile> {
    upload
        .files
        .into_iter()
        .map(|file| MultipartUploadFile {
            rel_path: file.rel_path,
            parts: file
                .urls
                .parts
                .into_iter()
                .map(|part| MultipartUploadPart {
                    part: part.part,
                    url: part.url,
                    size_bytes: part.size_bytes,
                })
                .collect(),
        })
        .collect()
}
