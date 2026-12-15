mod get;
mod group;
mod list;

use tracel_client::console::metabolic::MetabolicProgramResponse;

pub use group::group;

/// The model version a program serves, such as "acme/weights/qwen3-8b v3".
fn model_text(program: &MetabolicProgramResponse) -> String {
    match &program.model_version {
        Some(served) => format!(
            "{}/{}/{} v{}",
            served.namespace, served.project, served.model_name, served.version
        ),
        None => format!("unknown version {}", program.model_version_id),
    }
}
