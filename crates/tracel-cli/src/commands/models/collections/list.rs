use std::io;

use clap::Args;
use tracel_client::console::model_collection::request::ModelCollectionPageQuery;
use tracel_client::console::model_collection::response::ModelCollectionPageResponse;

use crate::command::{Command, Effect, Project};
use crate::context::CliContext;
use crate::ui::{Human, Paging, Render, SearchedPage, Table, list_summary, nothing_listed, when};

/// List the project's collections
#[derive(Args, Debug)]
#[command(
    mut_arg("limit", |limit| limit.help("Show this many collections per page")),
    mut_arg("search", |search| search.help("Show only the collections whose name matches this text"))
)]
pub struct ListCollections {
    #[command(flatten)]
    pub paging: Paging,
}

impl Command for ListCollections {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = SearchedPage<ModelCollectionPageResponse>;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let Paging {
            page,
            limit,
            search,
        } = self.paging;
        let console = project.connect(context)?;
        let listed = console.ask(|client, project| {
            client.list_model_collections(
                &project.namespace,
                &project.name,
                &ModelCollectionPageQuery {
                    page,
                    limit,
                    search: search.clone(),
                },
            )
        })?;
        Ok(SearchedPage {
            page: listed,
            search,
        })
    }
}

impl Render for SearchedPage<ModelCollectionPageResponse> {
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
        Some(list_summary(
            self.page.items.len(),
            self.page.total,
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

    fn empty_page(search: Option<&str>) -> SearchedPage<ModelCollectionPageResponse> {
        SearchedPage {
            page: ModelCollectionPageResponse {
                items: Vec::new(),
                total: 0,
                page: 0,
                per_page: 20,
            },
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
