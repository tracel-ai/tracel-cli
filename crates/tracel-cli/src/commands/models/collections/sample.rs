//! A collection for the tests of several modules.

use tracel_client::console::model::response::CreatedByUserResponse;
use tracel_client::console::model_collection::response::ModelCollectionResponse;

/// The collection "Qwen3.8 27B", which holds 3 models and is described by `description`.
pub fn collection(description: Option<&str>) -> ModelCollectionResponse {
    ModelCollectionResponse {
        id: "0c9f2c9e-6f3d-4f56-8a60-1c1d5d2f7a11".into(),
        project_id: 4,
        slug: "qwen3.8-27b".into(),
        name: "Qwen3.8 27B".into(),
        description: description.map(Into::into),
        created_by: CreatedByUserResponse {
            id: 2,
            username: "alice".into(),
            namespace: "alice".into(),
            profile_picture_url: None,
        },
        created_at: "2026-12-01T10:00:00Z".into(),
        model_count: 3,
    }
}
