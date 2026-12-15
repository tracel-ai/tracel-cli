use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use anyhow::Context;
use serde::Serialize;
use tracel_artifact::upload::{MultipartUploadFile, MultipartUploadPart};
use tracel_client::console::Client;
use tracel_client::console::project::request::{
    PublishArtifactRequest, PublishBinaryRequest, PublishProjectVersionRequest,
    PublishSourceRequest,
};

use super::binary_build::{build_binary, build_executables};
use super::target_choice::{install_missing_targets, select_targets};
use super::{Mode, Packaging};
use crate::command::Project;
use crate::context::CliContext;
use crate::packaging::{
    BuildDriver, CrossBuild, Executable, Notice, PackageStep, ReleaseBuild, choose_driver,
    detect_drivers, file_sha256_and_size, host_target, installed_targets, missing_targets,
    package_workspace, plan_cross_build, pretty_name, target_triple, workspace_digest,
};
use crate::transfer::upload_files;
use crate::ui::{Terminal, Unanswered, counted, size};
use crate::workspace::{Binary, WorkspaceInfo, binaries, find_binary};

/// A code version ready to upload: the digest of its content, its publish request, each
/// file by the key of its upload URL, and the targets it was built for.
pub struct BuiltPackage {
    pub mode: Mode,
    pub digest: String,
    targets: Vec<String>,
    request: PublishArtifactRequest,
    uploads: Vec<(String, PathBuf)>,
}

/// A code version of the project, as `tracel package` reports it.
#[derive(Serialize)]
pub struct PackagedCodeVersion {
    pub namespace: String,
    pub project: String,
    pub digest: String,
    pub version_id: String,
    pub mode: Mode,
    pub targets: Vec<String>,
    /// False when the same content was already packaged.
    pub uploaded: bool,
}

/// Build the workspace in the mode from `packaging`, asking for one when it is missing.
pub fn build_package(
    context: &CliContext,
    workspace: &WorkspaceInfo,
    packaging: &Packaging,
) -> anyhow::Result<BuiltPackage> {
    let mode = packaging.choose_mode(context.terminal())?;

    match mode {
        Mode::Source => build_source_package(context, workspace),
        Mode::Binary => build_binary_package(context, workspace, packaging),
    }
}

fn build_source_package(
    context: &CliContext,
    workspace: &WorkspaceInfo,
) -> anyhow::Result<BuiltPackage> {
    let spinner = context.terminal().spinner("Packaging the workspace");
    let result = package_workspace(workspace, |step| {
        spinner.set_message(progress_message(step))
    })
    .context("Can't package the workspace")?;
    spinner.clear();

    Ok(BuiltPackage {
        mode: Mode::Source,
        digest: result.digest,
        targets: Vec::new(),
        request: PublishArtifactRequest::Source {
            source: PublishSourceRequest {
                checksum: result.checksum,
                size: result.size,
            },
        },
        uploads: vec![("source.zip".to_string(), result.path)],
    })
}

/// Say what packaging the source is doing.
fn progress_message(step: PackageStep) -> String {
    match step {
        PackageStep::ListingFiles => "Listing files".to_string(),
        PackageStep::Compressing { files } => {
            format!("Compressing {}", counted(files, ["file", "files"]))
        }
        PackageStep::ComputingChecksum { uncompressed_bytes } => {
            format!("Computing the checksum of {}", size(uncompressed_bytes))
        }
    }
}

fn build_binary_package(
    context: &CliContext,
    workspace: &WorkspaceInfo,
    packaging: &Packaging,
) -> anyhow::Result<BuiltPackage> {
    let host = host_target()?;
    let installed = installed_targets();

    let selected = select_targets(context.terminal(), &packaging.targets, host, &installed)?;

    // Offer to install the chosen cross targets whose standard library is missing.
    let missing = missing_targets(&selected, host, &installed);
    install_missing_targets(context.terminal(), &missing, packaging.install_targets)?;

    // Only the binaries are uploaded, but the code version is the source they are built from.
    let digest = workspace_digest(workspace)?;

    let root = &workspace.workspace_root;
    let drivers = detect_drivers();
    let bin = packaging
        .bin
        .as_deref()
        .map(|name| find_binary(&binaries(&workspace.metadata), name))
        .transpose()?;
    let mut binaries = Vec::new();
    let mut uploads = Vec::new();

    for &(os, arch) in &selected {
        let triple = target_triple(os, arch);
        let is_host = (os, arch) == host;
        let driver = if is_host {
            BuildDriver::Cargo
        } else {
            choose_driver(host, (os, arch), &drivers)
        };

        let linker = if is_host {
            context.terminal().warning(&format!(
                "Only {} compute providers can run this build.",
                pretty_name(os, arch)
            ));
            None
        } else {
            let CrossBuild { linker, notices } = plan_cross_build(root, host, (os, arch), driver);
            tell(context.terminal(), &notices);
            linker
        };

        let path = build_release_binary(
            context,
            (!is_host).then_some(triple),
            driver,
            linker,
            bin.as_ref(),
        )?;
        let (checksum, size) = file_sha256_and_size(&path)?;
        binaries.push(PublishBinaryRequest {
            os,
            architecture: arch,
            checksum,
            size,
        });
        uploads.push((triple.to_string(), path));
    }

    Ok(BuiltPackage {
        mode: Mode::Binary,
        digest,
        targets: selected
            .iter()
            .map(|&(os, arch)| target_triple(os, arch).to_string())
            .collect(),
        request: PublishArtifactRequest::Binaries { binaries },
        uploads,
    })
}

/// Tell the user what a cross build relies on and how it may fail.
fn tell(terminal: &Terminal, notices: &[Notice]) {
    for notice in notices {
        match notice {
            Notice::Info(message) => terminal.info(message),
            Notice::Warning(message) => terminal.warning(message),
        }
    }
}

/// Build the release binary with `driver`, for `target` when cross-building, and return
/// its path. A `bin` is the only binary built, as `tracel run` builds it, so the build
/// `tracel run` made for this machine is reused; otherwise the user picks one when the
/// build makes several.
fn build_release_binary(
    context: &CliContext,
    target: Option<&str>,
    driver: BuildDriver,
    linker: Option<&str>,
    bin: Option<&Binary>,
) -> anyhow::Result<PathBuf> {
    let build = ReleaseBuild::new(driver, target, linker, bin);
    let building = match target {
        Some(triple) => format!("Building for {triple}"),
        None => "Building the binary".to_string(),
    };
    let terminal = context.terminal();
    match bin {
        Some(bin) => build_binary(terminal, build, &building, bin),
        None => choose_executable(terminal, build_executables(terminal, build, &building)?),
    }
}

/// The path of the only executable a build made, else of the one the user picks.
fn choose_executable(terminal: &Terminal, executables: Vec<Executable>) -> anyhow::Result<PathBuf> {
    let names: Vec<&str> = executables
        .iter()
        .map(|executable| executable.name.as_str())
        .collect();
    match executables.len() {
        0 => anyhow::bail!("The build made no binary."),
        1 => Ok(executables[0].path.clone()),
        _ => {
            let items: Vec<(PathBuf, String, &str)> = executables
                .iter()
                .map(|executable| {
                    let path = &executable.path;
                    (
                        path.clone(),
                        path.file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_else(|| path.display().to_string()),
                        "",
                    )
                })
                .collect();
            terminal.select(
                "Binary",
                &items,
                None,
                Unanswered::new(
                    format!("Several binaries were built: {}.", names.join(", ")),
                    "Pass --bin <name>.",
                ),
            )
        }
    }
}

impl BuiltPackage {
    /// Upload the package as a code version of the project: the files the code version
    /// with this digest doesn't have yet, or nothing when it has them all.
    pub fn publish(
        self,
        context: &CliContext,
        client: &Client,
        project: &Project,
    ) -> anyhow::Result<PackagedCodeVersion> {
        let response = client
            .publish_project_version_urls(
                &project.namespace,
                &project.name,
                PublishProjectVersionRequest {
                    digest: self.digest.clone(),
                    artifact: self.request,
                },
            )
            .with_context(|| format!("Can't start the upload to {project}"))?;

        let mut version = PackagedCodeVersion {
            namespace: project.namespace.clone(),
            project: project.name.clone(),
            digest: self.digest,
            version_id: response.id,
            mode: self.mode,
            targets: self.targets,
            uploaded: false,
        };
        let Some(urls) = response.urls else {
            return Ok(version);
        };
        let uploads = requested(self.uploads, &urls);
        if uploads.is_empty() {
            return Ok(version);
        }

        let mut files = BTreeMap::new();
        let mut plan = Vec::with_capacity(uploads.len());
        for (key, url, path) in uploads {
            let size_bytes = std::fs::metadata(&path)
                .with_context(|| format!("Can't read '{}'", path.display()))?
                .len();
            plan.push(MultipartUploadFile {
                rel_path: key.clone(),
                parts: vec![MultipartUploadPart {
                    part: 1,
                    url: url.to_string(),
                    size_bytes,
                }],
            });
            files.insert(key, path);
        }
        upload_files(
            context.terminal(),
            "Uploading the code version",
            &files,
            &plan,
        )?;

        client
            .complete_project_version_upload(&project.namespace, &project.name, &version.version_id)
            .with_context(|| format!("Can't finish the upload to {project}"))?;

        version.uploaded = true;
        Ok(version)
    }
}

/// The files of a package the Tracel Console asked for, each with its upload URL. A file
/// the code version already has gets no URL and is left out.
fn requested(
    uploads: Vec<(String, PathBuf)>,
    urls: &HashMap<String, String>,
) -> Vec<(String, &str, PathBuf)> {
    uploads
        .into_iter()
        .filter_map(|(key, path)| urls.get(&key).map(|url| (key, url.as_str(), path)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_upload_urls_for_some_files_when_choosing_what_to_upload_then_only_those_files_are_uploaded()
     {
        let uploads = vec![
            (
                "x86_64-unknown-linux-gnu".to_string(),
                PathBuf::from("linux"),
            ),
            ("aarch64-apple-darwin".to_string(), PathBuf::from("macos")),
        ];
        let urls = HashMap::from([(
            "aarch64-apple-darwin".to_string(),
            "https://storage/macos".to_string(),
        )]);

        let requested = requested(uploads, &urls);

        assert_eq!(
            requested,
            [(
                "aarch64-apple-darwin".to_string(),
                "https://storage/macos",
                PathBuf::from("macos")
            )]
        );
    }
}
