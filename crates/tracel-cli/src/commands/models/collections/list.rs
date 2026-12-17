use std::io;

use clap::Args;
use tracel_client::console::model_collection::request::ModelCollectionPageQuery;
use tracel_client::console::model_collection::response::ModelCollectionResponse;

use crate::command::{Command, Effect, Project};
use crate::console::{listed_page, page_request};
use crate::context::CliContext;
use crate::ui::{Human, Listed, Paging, Render, SearchedPage, Table, nothing_listed, when};

/// List the project's collections
#[derive(Args, Debug)]
pub struct ListCollections {
    #[command(flatten)]
    pub paging: Paging,
    /// Show only the collections whose name matches this text
    #[arg(long, value_name = "TEXT")]
    pub search: Option<String>,
}

impl Command for ListCollections {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str =
        "The collections, as the Tracel Console describes them, in `items` with their `total`.";
    type Scope = Project;
    type Output = SearchedPage<Listed<ModelCollectionResponse>>;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let Self { paging, search } = self;
        let page = paging.page();
        let console = project.connect(context)?;
        let answer = console.ask(|client, project| {
            client.list_model_collections(
                &project.namespace,
                &project.name,
                &ModelCollectionPageQuery {
                    page: page_request(page),
                    search: search.clone(),
                },
            )
        })?;
        Ok(SearchedPage {
            page: listed_page(answer, page, "collections")?,
            search,
        })
    }
}

impl Render for SearchedPage<Listed<ModelCollectionResponse>> {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["SLUG", "NAME", "MODELS", "CREATED AT"])
            .shrink("NAME")
            .rows(self.page.items.iter().map(|collection| {
                [
                    collection.slug.clone(),
                    collection.name.clone(),
                    collection.model_count.to_string(),
                    when(&collection.created_at),
                ]
            }))
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(self.page.tally(
            ["collection", "collections"],
            &nothing_listed(
                self.search.as_deref(),
                "collections",
                "No collections in this project yet.",
            ),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_page(search: Option<&str>) -> SearchedPage<Listed<ModelCollectionResponse>> {
        SearchedPage {
            page: Vec::new().into(),
            search: search.map(Into::into),
        }
    }

    #[test]
    fn given_a_search_that_matched_nothing_when_summing_up_the_list_then_the_search_is_named() {
        let summary = empty_page(Some("qwen")).summary().unwrap();

        assert!(summary.contains("'qwen'"), "{summary}");
    }

    #[test]
    fn given_no_search_and_no_collections_when_summing_up_the_list_then_no_search_is_named() {
        let summary = empty_page(None).summary().unwrap();

        assert!(!summary.contains("match"), "{summary}");
    }
}
