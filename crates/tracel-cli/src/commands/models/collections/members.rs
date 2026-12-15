//! The models of a collection, as `models list` shows models.

use tracel_client::console::model::response::{ModelListResponse, ModelResponse};
use tracel_client::console::model_catalog::request::ModelCatalogPageQuery;
use tracel_client::console::model_catalog::response::{
    ModelCatalogModelPageResponse, ModelCatalogModelResponse,
};
use tracel_client::console::model_collection::response::ModelCollectionReferenceResponse;

use super::get::read_collection;
use super::resource::collection;
use crate::console::ProjectConsole;

/// The most models the Tracel Console gives in one page.
const MODELS_PER_PAGE: u32 = 100;

/// Read every model of collection `slug`, a page at a time.
pub fn read_members(console: &ProjectConsole, slug: &str) -> anyhow::Result<ModelListResponse> {
    let found = read_collection(console, slug)?;
    let holder = ModelCollectionReferenceResponse {
        slug: found.slug,
        name: found.name,
    };
    let mut models = Vec::new();
    let mut page = 0;
    loop {
        let listed = read_page(console, slug, page)?;
        let finished = is_last_page(&listed, models.len());
        models.extend(listed.items.into_iter().map(|model| member(model, &holder)));
        if finished {
            return Ok(ModelListResponse {
                total: models.len(),
                items: models,
            });
        }
        page += 1;
    }
}

fn read_page(
    console: &ProjectConsole,
    slug: &str,
    page: u32,
) -> anyhow::Result<ModelCatalogModelPageResponse> {
    console.find(collection(slug), |client, project| {
        client.list_model_collection_models(
            &project.namespace,
            &project.name,
            slug,
            &ModelCatalogPageQuery {
                page: Some(page),
                limit: Some(MODELS_PER_PAGE),
                search: None,
                with_newest_ready_version: false,
            },
        )
    })
}

/// Whether `page` is the last to read, once `read` models came before it. An empty page ends
/// the reading as well, for a collection that lost models while it was read.
fn is_last_page(page: &ModelCatalogModelPageResponse, read: usize) -> bool {
    page.items.is_empty() || (read + page.items.len()) as u64 >= page.total
}

/// A model of the collection `holder`, as the list of the project's models shows it. The
/// Tracel Console doesn't tell a collection's models which collection they are in.
fn member(
    model: ModelCatalogModelResponse,
    holder: &ModelCollectionReferenceResponse,
) -> ModelResponse {
    ModelResponse {
        id: model.id,
        project_id: model.project_id,
        name: model.name,
        display_name: model.display_name,
        description: model.description,
        created_by: model.created_by,
        created_at: model.created_at,
        version_count: model.version_count,
        latest_version: model.latest_version,
        aliases: model.aliases,
        collection: Some(holder.clone()),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::commands::models::sample;

    fn page(models: usize, total: u64) -> ModelCatalogModelPageResponse {
        let model = sample::model("weights", None);
        ModelCatalogModelPageResponse {
            items: (0..models)
                .map(|_| ModelCatalogModelResponse {
                    id: model.id.clone(),
                    project_id: model.project_id,
                    name: model.name.clone(),
                    display_name: model.display_name.clone(),
                    description: None,
                    created_by: model.created_by.clone(),
                    created_at: model.created_at.clone(),
                    version_count: model.version_count,
                    latest_version: model.latest_version,
                    aliases: Vec::new(),
                    newest_ready_version: None,
                })
                .collect(),
            total,
            page: 0,
            per_page: MODELS_PER_PAGE,
        }
    }

    #[rstest]
    #[case::the_first_of_two_pages(page(100, 150), 0, false)]
    #[case::the_second_of_two_pages(page(50, 150), 100, true)]
    #[case::the_only_page(page(3, 3), 0, true)]
    #[case::a_page_with_nothing_though_more_were_counted(page(0, 150), 100, true)]
    fn given_a_page_and_the_models_read_before_it_when_asking_whether_it_is_the_last_then_the_total_decides(
        #[case] page: ModelCatalogModelPageResponse,
        #[case] read: usize,
        #[case] expected: bool,
    ) {
        assert_eq!(is_last_page(&page, read), expected);
    }

    #[test]
    fn given_a_model_of_a_collection_when_listing_it_as_a_model_then_it_names_the_collection_it_is_in()
     {
        let holder = ModelCollectionReferenceResponse {
            slug: "qwen3.8-27b".into(),
            name: "Qwen3.8 27B".into(),
        };

        let listed = member(page(1, 1).items.remove(0), &holder);

        let collection = listed.collection.unwrap();
        assert_eq!(collection.slug, "qwen3.8-27b");
        assert_eq!(collection.name, "Qwen3.8 27B");
    }
}
