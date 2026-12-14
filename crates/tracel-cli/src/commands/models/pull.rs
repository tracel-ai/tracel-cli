use std::path::{Path, PathBuf};

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;
use tracel_client::console::model::response::ModelVersionResponse;

use super::resource::{model_version, version_or_alias};
use crate::command::{Command, Effect, Project};
use crate::context::CliContext;
use crate::error::CliError;
use crate::transfer::{
    DownloadFile, DownloadResult, download_files, require_directory, require_plain_name,
};
use crate::ui::{FlowResult, Layout, size};

/// Download a model version
#[derive(Args, Debug)]
pub struct PullModel {
    /// Model name
    #[arg(value_name = "MODEL", value_parser = NonEmptyStringValueParser::new())]
    pub model: String,
    /// Download this version: latest, 7, v7 or an alias
    #[arg(long, value_name = "REF", default_value = "latest", value_parser = NonEmptyStringValueParser::new())]
    pub version: String,
    /// Download into this directory
    #[arg(short, long, value_name = "DIR")]
    pub directory: Option<PathBuf>,
    /// Overwrite existing files
    #[arg(long)]
    pub force: bool,
}

#[derive(Serialize)]
pub struct ModelPulled {
    pub model: String,
    pub version: ModelVersionResponse,
    pub directory: PathBuf,
    pub files: Vec<DownloadResult>,
    pub bytes: u64,
}

impl Command for PullModel {
    const NAME: &'static str = "pull";
    const EFFECT: Effect = Effect::Write;
    type Scope = Project;
    type Output = FlowResult<ModelPulled>;

    fn layout(&self) -> Layout {
        Layout::flow(format!(
            "Download model '{}' ({})",
            self.model, self.version
        ))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        require_destination(self.directory.as_deref(), &self.model)?;
        let console = project.connect(context)?;
        let version = console.find(
            version_or_alias(&self.model, &self.version),
            |client, project| {
                client.resolve_model_version_ref(
                    &project.namespace,
                    &project.name,
                    &self.model,
                    &self.version,
                )
            },
        )?;
        let directory = self
            .directory
            .unwrap_or_else(|| default_directory(&self.model, version.version));
        let response = console.find(
            model_version(&self.model, version.version),
            |client, project| {
                client.presign_model_download(
                    &project.namespace,
                    &project.name,
                    &self.model,
                    version.version,
                )
            },
        )?;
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
        let files = download_files(context.terminal(), &directory, &files, self.force)?;
        let bytes = files.iter().map(|file| file.bytes).sum();
        let summary = format!(
            "Downloaded '{}' v{} ({}) to {}.",
            self.model,
            version.version,
            size(bytes),
            directory.display()
        );
        Ok(FlowResult::new(
            ModelPulled {
                model: self.model,
                version,
                directory,
                files,
                bytes,
            },
            summary,
        ))
    }
}

/// Fail before asking the Tracel Console anything when the download has nowhere to go:
/// `directory` isn't one, or there is none and `model` can't name one.
fn require_destination(directory: Option<&Path>, model: &str) -> Result<(), CliError> {
    match directory {
        Some(directory) => require_directory(directory),
        None => require_plain_name("Model name", model),
    }
}

/// Where a download goes when the user chose no directory.
fn default_directory(model: &str, version: u32) -> PathBuf {
    PathBuf::from(format!("./{model}-v{version}"))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::{ErrorKind, ErrorReport};

    #[test]
    fn given_a_model_version_when_choosing_where_to_download_then_it_is_a_directory_named_after_both()
     {
        let directory = default_directory("weights", 7);

        assert_eq!(directory, PathBuf::from("./weights-v7"));
    }

    #[test]
    fn given_a_plain_model_name_when_pulling_without_a_directory_then_it_names_one() {
        let required = require_destination(None, "weights");

        assert!(required.is_ok());
    }

    #[rstest]
    #[case::nested("team/weights")]
    #[case::parent("../weights")]
    #[case::absolute("/weights")]
    fn given_a_model_name_that_is_not_one_plain_directory_when_pulling_without_a_directory_then_one_must_be_passed(
        #[case] model: &str,
    ) {
        let error = anyhow::Error::new(require_destination(None, model).unwrap_err());

        let report = ErrorReport::new(&error);
        assert_eq!(crate::error::classify(&error), ErrorKind::Usage);
        assert!(report.hint.unwrap().contains("--directory"));
    }

    #[test]
    fn given_a_directory_when_pulling_then_any_model_name_is_fine() {
        let required = require_destination(Some(Path::new("./out")), "team/weights");

        assert!(required.is_ok());
    }
}
