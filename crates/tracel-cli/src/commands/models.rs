use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use clap::{Args, Subcommand};
use serde::Serialize;
use serde_json::Value;
use tracel_artifact::upload::{MultipartUploadFile, MultipartUploadPart};
use tracel_client::console::model::request::{
    ModelFileSpecRequest, ModelVersionListState, PromoteModelVersionRequest,
    RequestModelVersionUploadRequest, SetModelAliasRequest,
};
use tracel_client::console::model::response::{
    ModelAliasListResponse, ModelAliasResponse, ModelListResponse, ModelResponse,
    ModelVersionListResponse, ModelVersionResponse, ModelVersionSourceKindResponse,
    ModelVersionStateResponse,
};

use crate::commands::login::get_client_and_login_if_needed;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::helpers::{
    DownloadFile, DownloadResult, Resource, download_files, ensure_model_exists,
    file_model_into_collection, map_resource_error, parse_metadata, resolve_namespace_project,
    select_artifact, upload_files, validate_auto_create, validate_rel_path,
};
use crate::tools::fs::{build_file_specs, collect_files};
use crate::tools::tracel_config::TracelProject;
use crate::ui::{
    Declined, Details, Human, Layout, Outcome, Render, Table, counted, list_summary, short_digest,
    size, when,
};

#[derive(Args, Debug)]
pub struct ModelsArgs {
    #[command(subcommand)]
    pub command: ModelsCommands,
}

impl ModelsArgs {
    pub fn layout(&self) -> Layout {
        match &self.command {
            ModelsCommands::Pull(args) => Layout::flow(format!(
                "Download model '{}' ({})",
                args.model, args.version
            )),
            ModelsCommands::Push(args) => {
                Layout::flow(format!("Upload a version of model '{}'", args.model_name))
            }
            ModelsCommands::Promote(args) => Layout::flow(format!(
                "Promote artifact '{}' of experiment {} to model '{}'",
                args.artifact, args.experiment, args.model
            )),
            ModelsCommands::Alias(AliasArgs {
                command: AliasCommands::Set(args),
            }) => Layout::flow(format!(
                "Point alias '{}' of model '{}' at v{}",
                args.alias, args.model, args.version
            )),
            ModelsCommands::Alias(AliasArgs {
                command: AliasCommands::Remove(args),
            }) => Layout::flow(format!(
                "Remove alias '{}' of model '{}'",
                args.alias, args.model
            )),
            _ => Layout::Read,
        }
    }
}

#[derive(Subcommand, Debug)]
pub enum ModelsCommands {
    /// List the project's models
    List,
    /// Show a model, or one of its versions
    Get(GetArgs),
    /// List a model's versions
    Versions(VersionsArgs),
    /// Download a model version
    Pull(PullArgs),
    /// Upload a directory as a new model version
    Push(PushArgs),
    /// Make an experiment artifact a new model version
    Promote(PromoteArgs),
    /// List, set or remove model aliases
    Alias(AliasArgs),
}

#[derive(Args, Debug)]
pub struct GetArgs {
    /// Model name
    #[arg(value_name = "MODEL", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub model: String,
    /// Show this version: latest, 7, v7 or an alias
    #[arg(long, value_name = "REF", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub version: Option<String>,
}

#[derive(Args, Debug)]
pub struct VersionsArgs {
    /// Model name
    #[arg(value_name = "MODEL", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub model: String,
    /// Include pending, failed and deleted versions
    #[arg(long)]
    pub all: bool,
}

#[derive(Args, Debug)]
pub struct PullArgs {
    /// Model name
    #[arg(value_name = "MODEL", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub model: String,
    /// Download this version: latest, 7, v7 or an alias
    #[arg(long, value_name = "REF", default_value = "latest", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub version: String,
    /// Download into this directory
    #[arg(short, long, value_name = "DIR")]
    pub directory: Option<PathBuf>,
    /// Overwrite existing files
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Debug)]
pub struct PushArgs {
    /// Model name
    #[arg(value_name = "MODEL", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub model_name: String,
    /// Upload the files in this directory
    #[arg(short, long, value_name = "DIR")]
    pub directory: PathBuf,
    /// Create the model if it's missing (true or false)
    #[arg(long, short, value_name = "BOOL")]
    pub auto_create: Option<bool>,
    /// Describe a model it creates
    #[arg(long, requires = "auto_create", value_name = "TEXT")]
    pub description: Option<String>,
    /// Attach this JSON object to the new version
    #[arg(long, value_name = "JSON", value_parser = parse_metadata)]
    pub metadata: Option<Value>,
    /// File the model into this collection first
    #[arg(long, value_name = "SLUG", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub collection: Option<String>,
}

#[derive(Args, Debug)]
pub struct PromoteArgs {
    /// Model name
    #[arg(value_name = "MODEL", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub model: String,
    /// Promote from this experiment number
    #[arg(long, value_name = "NUM", value_parser = clap::value_parser!(i32).range(1..))]
    pub experiment: i32,
    /// Promote this artifact, by name or id
    #[arg(long, value_name = "NAME|ID", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub artifact: String,
    /// Point this alias at the new version
    #[arg(long, value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub alias: Option<String>,
    /// Attach this JSON object to the new version
    #[arg(long, value_name = "JSON", value_parser = parse_metadata)]
    pub metadata: Option<Value>,
    /// Create the model if it's missing (true or false)
    #[arg(long, value_name = "BOOL")]
    pub auto_create: Option<bool>,
    /// Describe a model it creates
    #[arg(long, requires = "auto_create", value_name = "TEXT")]
    pub description: Option<String>,
    /// File the model into this collection first
    #[arg(long, value_name = "SLUG", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub collection: Option<String>,
}

#[derive(Args, Debug)]
pub struct AliasArgs {
    #[command(subcommand)]
    pub command: AliasCommands,
}

#[derive(Subcommand, Debug)]
pub enum AliasCommands {
    /// List a model's aliases
    List(AliasListArgs),
    /// Point an alias at a ready version
    Set(AliasSetArgs),
    /// Remove an alias
    Remove(AliasRemoveArgs),
}

#[derive(Args, Debug)]
pub struct AliasListArgs {
    /// Model name
    #[arg(value_name = "MODEL", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub model: String,
}

#[derive(Args, Debug)]
pub struct AliasSetArgs {
    /// Model name
    #[arg(value_name = "MODEL", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub model: String,
    /// Alias name
    #[arg(value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub alias: String,
    /// Version number
    #[arg(value_parser = clap::value_parser!(u32).range(1..))]
    pub version: u32,
    /// Move it only if it points at this version now
    #[arg(long, value_name = "VERSION", value_parser = clap::value_parser!(u32).range(1..))]
    pub expect: Option<u32>,
}

#[derive(Args, Debug)]
pub struct AliasRemoveArgs {
    /// Model name
    #[arg(value_name = "MODEL", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub model: String,
    /// Alias name
    #[arg(value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub alias: String,
}

#[derive(Serialize)]
struct ModelPulled {
    model: String,
    version: ModelVersionResponse,
    directory: PathBuf,
    files: Vec<DownloadResult>,
    bytes: u64,
}

#[derive(Serialize)]
struct AliasRemoved {
    model: String,
    alias: String,
    removed: bool,
}

impl Render for ModelListResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new([
            "NAME",
            "COLLECTION",
            "VERSIONS",
            "LATEST",
            "ALIASES",
            "CREATED AT",
        ])
        .shrink("ALIASES")
        .rows(self.items.iter().map(|model| {
            [
                model.name.clone(),
                model
                    .collection
                    .as_ref()
                    .map(|collection| collection.slug.clone())
                    .unwrap_or_default(),
                model.version_count.to_string(),
                latest_version(model.latest_version),
                alias_summary(&model.aliases),
                when(&model.created_at),
            ]
        }))
        .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(list_summary(
            self.items.len(),
            self.total as u64,
            ["model", "models"],
            "No models in this project yet.",
        ))
    }
}

impl Render for ModelResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        let details = Details::new();
        let details = if self.display_name == self.name {
            details
        } else {
            details.field("Display name", &self.display_name)
        };
        let details = match &self.collection {
            Some(collection) => details.field(
                "Collection",
                format!("{} ({})", collection.name, collection.slug),
            ),
            None => details,
        };
        details
            .optional("Description", self.description.as_ref())
            .field("Versions", self.version_count)
            .field("Aliases", alias_summary(&self.aliases))
            .field("Created at", when(&self.created_at))
            .field("Created by", &self.created_by.username)
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(match self.latest_version {
            Some(version) => format!("Model '{}' is at v{version}.", self.name),
            None => format!("Model '{}' has no versions yet.", self.name),
        })
    }
}

impl Render for ModelVersionResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        let details = Details::new()
            .field("Source", source_name(self.source_kind))
            .optional(
                "Experiment",
                self.experiment
                    .as_ref()
                    .map(|experiment| experiment.experiment_num),
            )
            .field("Size", size(self.size))
            .field("Digest", short_digest(&self.digest))
            .field("Aliases", self.aliases.join(", "))
            .field("Created at", when(&self.created_at))
            .field("Created by", &self.created_by.username);
        match &self.failure_reason {
            Some(reason) => details.field("Failure reason", reason),
            None => details,
        }
        .write(out)?;
        out.heading("Files")?;
        Table::new(["PATH", "SIZE", "CHECKSUM"])
            .empty("No files.")
            .rows(self.manifest.files.iter().map(|file| {
                [
                    file.rel_path.clone(),
                    size(file.size_bytes),
                    short_digest(&file.checksum).to_string(),
                ]
            }))
            .write(out)?;
        Details::new()
            .section("Metadata", &self.metadata)
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(format!(
            "Version v{} is {}.",
            self.version,
            state_name(self.state)
        ))
    }
}

impl Render for ModelVersionListResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new([
            "VERSION",
            "STATE",
            "SOURCE",
            "SIZE",
            "ALIASES",
            "CREATED AT",
        ])
        .shrink("ALIASES")
        .rows(self.items.iter().map(|version| {
            let source = match &version.experiment {
                Some(experiment) => format!(
                    "{} (experiment {})",
                    source_name(version.source_kind),
                    experiment.experiment_num
                ),
                None => source_name(version.source_kind).into(),
            };
            [
                format!("v{}", version.version),
                state_name(version.state).into(),
                source,
                size(version.size),
                version.aliases.join(", "),
                when(&version.created_at),
            ]
        }))
        .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(list_summary(
            self.items.len(),
            self.total as u64,
            ["version", "versions"],
            "No versions yet.",
        ))
    }
}

impl Render for ModelAliasListResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["ALIAS", "VERSION"])
            .rows(
                self.items
                    .iter()
                    .map(|alias| [alias.alias.clone(), format!("v{}", alias.version)]),
            )
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(list_summary(
            self.items.len(),
            self.total as u64,
            ["alias", "aliases"],
            "No aliases yet.",
        ))
    }
}

pub fn latest_version(version: Option<u32>) -> String {
    version
        .map(|version| format!("v{version}"))
        .unwrap_or_default()
}

pub fn alias_summary(aliases: &[ModelAliasResponse]) -> String {
    aliases
        .iter()
        .map(|alias| format!("{}=v{}", alias.alias, alias.version))
        .collect::<Vec<_>>()
        .join(", ")
}

fn state_name(state: ModelVersionStateResponse) -> &'static str {
    match state {
        ModelVersionStateResponse::Pending => "pending",
        ModelVersionStateResponse::Ready => "ready",
        ModelVersionStateResponse::Failed => "failed",
        ModelVersionStateResponse::Deleted => "deleted",
    }
}

fn source_name(source: ModelVersionSourceKindResponse) -> &'static str {
    match source {
        ModelVersionSourceKindResponse::Upload => "upload",
        ModelVersionSourceKindResponse::Promotion => "promotion",
    }
}

fn validate_download_directory(directory: Option<&Path>, model: &str) -> anyhow::Result<()> {
    if let Some(directory) = directory {
        if directory.as_os_str().is_empty() || (directory.exists() && !directory.is_dir()) {
            return Err(CliError::new(
                ErrorKind::Usage,
                format!("'{}' isn't a directory.", directory.display()),
            )
            .into());
        }
    } else if validate_rel_path(model).is_err() || Path::new(model).components().count() != 1 {
        return Err(CliError::new(
            ErrorKind::Usage,
            format!("Model name '{model}' needs an explicit destination directory."),
        )
        .with_hint("Pass --directory <DIR>.")
        .into());
    }
    Ok(())
}

pub fn handle_command(args: ModelsArgs, context: CliContext) -> anyhow::Result<Outcome> {
    let project = resolve_namespace_project(&context)?.project;
    let (namespace, name) = (&project.namespace, &project.name);
    let client = || get_client_and_login_if_needed(&context);
    match args.command {
        ModelsCommands::List => Ok(client()?.list_models(namespace, name)?.into()),
        ModelsCommands::Get(args) => {
            let client = client()?;
            match args.version {
                Some(reference) => Ok(client
                    .resolve_model_version_ref(namespace, name, &args.model, &reference)
                    .map_err(|error| {
                        map_resource_error(
                            error,
                            namespace,
                            name,
                            Resource::ModelVersionRef {
                                model: &args.model,
                                reference: &reference,
                            },
                        )
                    })?
                    .into()),
                None => Ok(client
                    .get_model(namespace, name, &args.model)
                    .map_err(|error| {
                        map_resource_error(error, namespace, name, Resource::Model(&args.model))
                    })?
                    .into()),
            }
        }
        ModelsCommands::Versions(args) => {
            let client = client()?;
            Ok(if args.all {
                client.list_model_versions_in_state(
                    namespace,
                    name,
                    &args.model,
                    ModelVersionListState::All,
                )
            } else {
                client.list_model_versions(namespace, name, &args.model)
            }
            .map_err(|error| {
                map_resource_error(error, namespace, name, Resource::Model(&args.model))
            })?
            .into())
        }
        ModelsCommands::Pull(args) => Ok(Outcome::data(pull(args, &context, &project)?)),
        ModelsCommands::Push(args) => Ok(Outcome::data(push(args, &context, &project)?)),
        ModelsCommands::Promote(args) => Ok(Outcome::data(promote(args, &context, &project)?)),
        ModelsCommands::Alias(args) => alias(args.command, &context, &project),
    }
}

fn pull(
    args: PullArgs,
    context: &CliContext,
    project: &TracelProject,
) -> anyhow::Result<ModelPulled> {
    let (namespace, name) = (&project.namespace, &project.name);
    validate_download_directory(args.directory.as_deref(), &args.model)?;
    let client = get_client_and_login_if_needed(context)?;
    let map_error = |error| {
        map_resource_error(
            error,
            namespace,
            name,
            Resource::ModelVersionRef {
                model: &args.model,
                reference: &args.version,
            },
        )
    };
    let version = client
        .resolve_model_version_ref(namespace, name, &args.model, &args.version)
        .map_err(map_error)?;
    let directory = args
        .directory
        .unwrap_or_else(|| PathBuf::from(format!("./{}-v{}", args.model, version.version)));
    let response = client
        .presign_model_download(namespace, name, &args.model, version.version)
        .map_err(map_error)?;
    let files: Vec<_> = response
        .files
        .into_iter()
        .map(|file| DownloadFile {
            rel_path: file.rel_path,
            url: file.url,
            size_bytes: Some(file.size_bytes),
            checksum: Some(file.checksum),
        })
        .collect();
    let files = download_files(context.terminal(), &directory, &files, args.force)?;
    let bytes = files.iter().map(|file| file.bytes).sum();
    context.terminal().outro(&format!(
        "Downloaded '{}' v{} ({}) to {}.",
        args.model,
        version.version,
        size(bytes),
        directory.display()
    ));
    Ok(ModelPulled {
        bytes,
        model: args.model,
        version,
        directory,
        files,
    })
}

fn push(
    args: PushArgs,
    context: &CliContext,
    project: &TracelProject,
) -> anyhow::Result<ModelVersionResponse> {
    let (namespace, name) = (&project.namespace, &project.name);
    validate_auto_create(args.auto_create, args.description.as_deref())?;
    let files = collect_push_files(&args.directory, context)?;
    let client = get_client_and_login_if_needed(context)?;
    if !ensure_model_exists(
        context,
        &client,
        namespace,
        name,
        &args.model_name,
        args.auto_create,
        args.description.clone(),
    )? {
        return Err(Declined::new("Nothing was uploaded.").into());
    }
    if let Some(collection) = &args.collection {
        file_model_into_collection(
            context,
            &client,
            namespace,
            name,
            &args.model_name,
            collection,
        )?;
    }

    let spinner = context.terminal().spinner(format!(
        "Reading {}",
        counted(files.len() as u64, ["file", "files"])
    ));
    let file_specs = build_file_specs(&files)?;
    spinner.clear();

    let spinner = context.terminal().spinner("Starting the upload");
    let upload_request = RequestModelVersionUploadRequest {
        files: file_specs
            .into_iter()
            .map(|f| ModelFileSpecRequest {
                rel_path: f.rel_path,
                size_bytes: f.size_bytes,
                checksum: f.checksum,
            })
            .collect(),
        metadata: args.metadata,
    };
    let upload = client
        .request_model_version_upload(namespace, name, &args.model_name, upload_request)
        .map_err(|e| map_resource_error(e, namespace, name, Resource::Model(&args.model_name)))?;
    spinner.clear();

    let plan: Vec<MultipartUploadFile> = upload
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
        .collect();
    let message = format!(
        "Uploading {}",
        counted(files.len() as u64, ["file", "files"])
    );
    upload_files(context.terminal(), message, &files, &plan)?;

    let map_error =
        |error| map_resource_error(error, namespace, name, Resource::Model(&args.model_name));
    client
        .complete_model_version_upload(namespace, name, &args.model_name, upload.version)
        .map_err(map_error)?;
    let version = client
        .get_model_version(namespace, name, &args.model_name, upload.version)
        .map_err(map_error)?;

    context.terminal().outro(&format!(
        "Uploaded '{}' v{} ({}).",
        args.model_name,
        upload.version,
        size(version.size)
    ));
    Ok(version)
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

fn promote(
    args: PromoteArgs,
    context: &CliContext,
    project: &TracelProject,
) -> anyhow::Result<ModelVersionResponse> {
    let (namespace, name) = (&project.namespace, &project.name);
    validate_auto_create(args.auto_create, args.description.as_deref())?;
    let client = get_client_and_login_if_needed(context)?;
    let artifacts = client
        .list_artifacts(namespace, name, args.experiment)
        .map_err(|error| {
            map_resource_error(
                error,
                namespace,
                name,
                Resource::Experiment(args.experiment),
            )
        })?;
    let index = select_artifact(
        artifacts
            .items
            .iter()
            .map(|artifact| (artifact.id.as_str(), artifact.name.as_str())),
        &args.artifact,
        args.experiment,
    )?;
    let artifact = &artifacts.items[index];
    if !ensure_model_exists(
        context,
        &client,
        namespace,
        name,
        &args.model,
        args.auto_create,
        args.description,
    )? {
        return Err(Declined::new("Nothing was promoted.").into());
    }
    if let Some(collection) = &args.collection {
        file_model_into_collection(context, &client, namespace, name, &args.model, collection)?;
    }
    let map_error =
        |error| map_resource_error(error, namespace, name, Resource::Model(&args.model));
    let mut version = client
        .promote_model_version(
            namespace,
            name,
            &args.model,
            PromoteModelVersionRequest {
                experiment_num: args.experiment,
                experiment_file_id: artifact.id.clone(),
                metadata: args.metadata,
            },
        )
        .map_err(map_error)?;
    if let Some(alias) = args.alias {
        client
            .set_model_alias(
                namespace,
                name,
                &args.model,
                &alias,
                SetModelAliasRequest {
                    version: version.version,
                    expected_current_version: None,
                },
            )
            .map_err(map_error)?;
        version = client
            .get_model_version(namespace, name, &args.model, version.version)
            .map_err(map_error)?;
    }
    context.terminal().outro(&format!(
        "Promoted artifact '{}' to '{}' v{}.",
        artifact.name, args.model, version.version
    ));
    Ok(version)
}

fn alias(
    command: AliasCommands,
    context: &CliContext,
    project: &TracelProject,
) -> anyhow::Result<Outcome> {
    let (namespace, name) = (&project.namespace, &project.name);
    match command {
        AliasCommands::List(args) => Ok(get_client_and_login_if_needed(context)?
            .list_model_aliases(namespace, name, &args.model)
            .map_err(|error| {
                map_resource_error(error, namespace, name, Resource::Model(&args.model))
            })?
            .into()),
        AliasCommands::Set(args) => {
            let alias = get_client_and_login_if_needed(context)?
                .set_model_alias(
                    namespace,
                    name,
                    &args.model,
                    &args.alias,
                    SetModelAliasRequest {
                        version: args.version,
                        expected_current_version: args.expect,
                    },
                )
                .map_err(|error| {
                    map_resource_error(
                        error,
                        namespace,
                        name,
                        Resource::ModelVersion {
                            model: &args.model,
                            version: args.version,
                        },
                    )
                })?;
            context.terminal().outro(&format!(
                "Alias '{}' of '{}' points to v{}.",
                alias.alias, args.model, alias.version
            ));
            Ok(Outcome::data(alias))
        }
        AliasCommands::Remove(args) => {
            get_client_and_login_if_needed(context)?
                .remove_model_alias(namespace, name, &args.model, &args.alias)
                .map_err(|error| {
                    map_resource_error(
                        error,
                        namespace,
                        name,
                        Resource::ModelAlias {
                            model: &args.model,
                            alias: &args.alias,
                        },
                    )
                })?;
            context.terminal().outro(&format!(
                "Removed alias '{}' from '{}'.",
                args.alias, args.model
            ));
            Ok(Outcome::data(AliasRemoved {
                model: args.model,
                alias: args.alias,
                removed: true,
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::{ErrorReport, classify};

    #[test]
    fn given_a_plain_model_name_when_pulling_without_a_directory_then_it_is_the_directory() {
        let checked = validate_download_directory(None, "weights");

        assert!(checked.is_ok());
    }

    #[rstest]
    #[case::nested("team/weights")]
    #[case::parent("../weights")]
    #[case::absolute("/weights")]
    fn given_a_model_name_that_is_not_one_plain_directory_when_pulling_without_a_directory_then_one_must_be_passed(
        #[case] model: &str,
    ) {
        let error = validate_download_directory(None, model).unwrap_err();

        assert_eq!(classify(&error), ErrorKind::Usage);
        assert!(
            ErrorReport::new(&error)
                .hint
                .unwrap()
                .contains("--directory")
        );
    }

    #[test]
    fn given_a_directory_when_pulling_then_any_model_name_is_fine() {
        let checked = validate_download_directory(Some(Path::new("./out")), "team/weights");

        assert!(checked.is_ok());
    }
}
