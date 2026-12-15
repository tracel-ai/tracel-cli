//! How the tables and details of models call what the Tracel Console tells about them.

use tracel_client::console::model::response::{
    ModelAliasResponse, ModelVersionSourceKindResponse, ModelVersionStateResponse,
};

/// The aliases of a model with the version each points at, such as "production=v7".
pub fn alias_summary(aliases: &[ModelAliasResponse]) -> String {
    aliases
        .iter()
        .map(|alias| format!("{}=v{}", alias.alias, alias.version))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The newest version of a model, such as "v7", or nothing when it has none.
pub fn latest_version(version: Option<u32>) -> String {
    version
        .map(|version| format!("v{version}"))
        .unwrap_or_default()
}

pub fn state_name(state: ModelVersionStateResponse) -> &'static str {
    match state {
        ModelVersionStateResponse::Pending => "pending",
        ModelVersionStateResponse::Ready => "ready",
        ModelVersionStateResponse::Failed => "failed",
        ModelVersionStateResponse::Deleted => "deleted",
    }
}

pub fn source_name(source: ModelVersionSourceKindResponse) -> &'static str {
    match source {
        ModelVersionSourceKindResponse::Upload => "upload",
        ModelVersionSourceKindResponse::Promotion => "promotion",
    }
}
