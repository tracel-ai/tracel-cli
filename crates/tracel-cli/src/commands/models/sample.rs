//! A model for the tests of several modules.

use tracel_client::console::model::response::{CreatedByUserResponse, ModelResponse};
use tracel_client::console::model_collection::response::ModelCollectionReferenceResponse;

/// Model `name`, at version 2, in the collection "Qwen3.8 27B" of slug `collection` when
/// there is one.
pub fn model(name: &str, collection: Option<&str>) -> ModelResponse {
    ModelResponse {
        id: "7d1b8a40-5a5e-4a6c-9a56-0d4a5f6a2b10".into(),
        project_id: 4,
        name: name.into(),
        display_name: name.into(),
        description: None,
        created_by: CreatedByUserResponse {
            id: 2,
            username: "alice".into(),
            namespace: "alice".into(),
            profile_picture_url: None,
        },
        created_at: "2026-12-01T10:00:00Z".into(),
        version_count: 2,
        latest_version: Some(2),
        aliases: Vec::new(),
        collection: collection.map(|slug| ModelCollectionReferenceResponse {
            slug: slug.into(),
            name: "Qwen3.8 27B".into(),
        }),
    }
}
