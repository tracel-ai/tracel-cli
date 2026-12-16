//! The models of a collection, as `models list` shows models.

use tracel_client::console::model::response::ModelResponse;
use tracel_client::console::model_catalog::request::ModelCatalogPageQuery;
use tracel_client::console::model_catalog::response::ModelCatalogModelResponse;
use tracel_client::console::model_collection::response::ModelCollectionReferenceResponse;

use super::get::read_collection;
use super::resource::collection;
use crate::console::{ProjectConsole, listed_page, page_request};
use crate::ui::{Listed, Page};

/// The models of collection `slug` on `page`, as `models list` shows them.
pub fn read_members(
    console: &ProjectConsole,
    slug: &str,
    page: Page,
) -> anyhow::Result<Listed<ModelResponse>> {
    let found = read_collection(console, slug)?;
    let holder = ModelCollectionReferenceResponse {
        slug: found.slug,
        name: found.name,
    };
    let answer = console.find(collection(slug), |client, project| {
        client.list_model_collection_models(
            &project.namespace,
            &project.name,
            slug,
            &ModelCatalogPageQuery {
                page: page_request(page),
                search: None,
                with_newest_ready_version: false,
            },
        )
    })?;
    let listed = listed_page(answer, page, "models")?;
    let models = listed.items.into_iter().map(|model| member(model, &holder));
    Ok(Listed::paged(models.collect(), listed.total, page))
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
    use super::*;
    use crate::commands::models::sample;

    fn catalog_model() -> ModelCatalogModelResponse {
        let model = sample::model("weights", None);
        ModelCatalogModelResponse {
            id: model.id,
            project_id: model.project_id,
            name: model.name,
            display_name: model.display_name,
            description: None,
            created_by: model.created_by,
            created_at: model.created_at,
            version_count: model.version_count,
            latest_version: model.latest_version,
            aliases: Vec::new(),
            newest_ready_version: None,
        }
    }

    #[test]
    fn given_a_model_of_a_collection_when_listing_it_as_a_model_then_it_names_the_collection_it_is_in()
     {
        let holder = ModelCollectionReferenceResponse {
            slug: "qwen3.8-27b".into(),
            name: "Qwen3.8 27B".into(),
        };

        let listed = member(catalog_model(), &holder);

        let collection = listed.collection.unwrap();
        assert_eq!(collection.slug, "qwen3.8-27b");
        assert_eq!(collection.name, "Qwen3.8 27B");
    }
}
