use std::io;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;
use tracel_client::console::model::response::ModelListResponse;

use super::collections::read_members;
use super::wording::{alias_summary, latest_version};
use crate::command::{Command, Effect, Project};
use crate::context::CliContext;
use crate::ui::{Human, Render, Table, list_summary, when};

/// List the project's models
#[derive(Args, Debug)]
pub struct ListModels {
    /// List only the models of this collection
    #[arg(long, value_name = "SLUG", value_parser = NonEmptyStringValueParser::new())]
    pub collection: Option<String>,
}

/// The models of the project, or of one of its collections.
#[derive(Serialize)]
#[serde(transparent)]
pub struct ListedModels {
    pub models: ModelListResponse,
    #[serde(skip)]
    pub collection: Option<String>,
}

impl Command for ListModels {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = ListedModels;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<ListedModels> {
        let console = project.connect(context)?;
        let models = match &self.collection {
            Some(slug) => read_members(&console, slug)?,
            None => console
                .ask(|client, project| client.list_models(&project.namespace, &project.name))?,
        };
        Ok(ListedModels {
            models,
            collection: self.collection,
        })
    }
}

impl Render for ListedModels {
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
        .rows(self.models.items.iter().map(|model| {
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
            self.models.items.len(),
            self.models.total as u64,
            ["model", "models"],
            &self.nothing_listed(),
        ))
    }
}

impl ListedModels {
    /// What an empty list says, for the project or for the collection.
    fn nothing_listed(&self) -> String {
        match &self.collection {
            Some(slug) => format!("No models in collection '{slug}' yet."),
            None => "No models in this project yet.".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::commands::models::sample;
    use crate::test_support::plain;

    #[test]
    fn given_models_in_a_collection_and_in_none_when_listing_them_then_each_row_shows_its_collection_or_none()
     {
        let listed = ListedModels {
            models: ModelListResponse {
                items: vec![
                    sample::model("weights", Some("qwen3.8-27b")),
                    sample::model("tokenizer", None),
                ],
                total: 2,
            },
            collection: None,
        };

        let text = plain(&listed);

        let row_of = |name: &str| text.lines().find(|line| line.starts_with(name)).unwrap();
        assert!(
            text.lines().next().unwrap().contains("COLLECTION"),
            "{text}"
        );
        assert!(row_of("weights").contains("qwen3.8-27b"), "{text}");
        assert!(!row_of("tokenizer").contains("qwen"), "{text}");
    }

    #[rstest]
    #[case::of_the_project(None, "in this project")]
    #[case::of_a_collection(Some("qwen3.8-27b"), "collection 'qwen3.8-27b'")]
    fn given_no_models_when_summing_up_the_list_then_it_names_where_there_are_none(
        #[case] collection: Option<&str>,
        #[case] named: &str,
    ) {
        let listed = ListedModels {
            models: ModelListResponse {
                items: Vec::new(),
                total: 0,
            },
            collection: collection.map(Into::into),
        };

        let summary = listed.summary().unwrap();

        assert!(summary.contains(named), "{summary}");
    }
}
