use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde_json::Value;
use tracel_artifact::upload::{MultipartUploadFile, MultipartUploadPart};
use tracel_client::console::model::request::{
    ModelFileSpecRequest, RequestModelVersionUploadRequest,
};
use tracel_client::console::model::response::{
    ModelVersionResponse, RequestModelVersionUploadResponse,
};

use super::collections::CollectionFiler;
use super::metadata::parse_metadata;
use super::model_creator::ModelCreator;
use super::resource::model;
use crate::command::{Command, Effect, Project};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::tools::fs::{FileMeta, build_file_specs, collect_files};
use crate::transfer::upload_files;
use crate::ui::{Declined, FlowResult, Layout, counted, size};

/// Upload a directory as a new model version
#[derive(Args, Debug)]
#[command(mut_arg("auto_create", |auto_create| auto_create.short('a')))]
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
    type Scope = Project;
    type Output = FlowResult<ModelVersionResponse>;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Upload a version of model '{}'", self.model_name))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        self.creator.validate()?;
        let files = collect_push_files(&self.directory, context)?;
        let console = project.connect(context)?;
        self.filer.check(&console)?;
        if !self
            .creator
            .ensure_model(&console, &self.model_name, context)?
        {
            return Err(Declined::new("Nothing was uploaded.").into());
        }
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
                upload_request(file_specs, self.metadata),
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

/// Tell the Tracel Console which files a new version holds.
fn upload_request(
    files: Vec<FileMeta>,
    metadata: Option<Value>,
) -> RequestModelVersionUploadRequest {
    RequestModelVersionUploadRequest {
        files: files
            .into_iter()
            .map(|file| ModelFileSpecRequest {
                rel_path: file.rel_path,
                size_bytes: file.size_bytes,
                checksum: file.checksum,
            })
            .collect(),
        metadata,
    }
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
