use clap::builder::NonEmptyStringValueParser;
use clap::{ArgGroup, Args};
use tracel_client::console::model_collection::request::UpdateModelCollectionRequest;
use tracel_client::console::model_collection::response::ModelCollectionResponse;

use super::get::read_collection;
use super::naming::explain_refusal;
use super::resource::collection;
use crate::command::{Command, Effect, Project};
use crate::context::CliContext;
use crate::ui::{FlowResult, Layout};

/// Rename a collection or change its description
///
/// What isn't given is kept as it is. A new name is refused as `create` refuses a name.
#[derive(Args, Debug)]
#[command(group(
    ArgGroup::new("change")
        .args(["name", "description", "no_description"])
        .multiple(true)
        .required(true)
))]
pub struct UpdateCollection {
    /// Collection slug
    #[arg(value_name = "SLUG", value_parser = NonEmptyStringValueParser::new())]
    pub collection: String,
    /// Rename it, which gives it a new slug
    #[arg(long, value_name = "NAME", value_parser = NonEmptyStringValueParser::new())]
    pub name: Option<String>,
    /// Replace its description
    #[arg(long, value_name = "TEXT", conflicts_with = "no_description")]
    pub description: Option<String>,
    /// Clear its description
    #[arg(long)]
    pub no_description: bool,
}

impl Command for UpdateCollection {
    const NAME: &'static str = "update";
    const EFFECT: Effect = Effect::Write;
    const RETURNS: &'static str = "The collection, as the Tracel Console describes it.";
    type Scope = Project;
    type Output = FlowResult<ModelCollectionResponse>;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Update collection '{}'", self.collection))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let console = project.connect(context)?;
        let current = read_collection(&console, &self.collection)?;
        let request = update_request(&current, &self);
        let new_name = request.name.clone();
        let updated = console
            .find(collection(&self.collection), |client, project| {
                client.update_model_collection(
                    &project.namespace,
                    &project.name,
                    &self.collection,
                    request,
                )
            })
            .map_err(|error| explain_refusal(error, console.project(), &new_name, context))?;
        let summary = updated_summary(&self.collection, &updated);
        Ok(FlowResult::new(updated, summary))
    }
}

/// Build the request that changes what `args` asks for and keeps the rest of `current`,
/// since the Tracel Console replaces both the name and the description.
fn update_request(
    current: &ModelCollectionResponse,
    args: &UpdateCollection,
) -> UpdateModelCollectionRequest {
    UpdateModelCollectionRequest {
        name: args.name.clone().unwrap_or_else(|| current.name.clone()),
        description: kept_description(current, args),
    }
}

/// The description the collection has afterwards.
fn kept_description(current: &ModelCollectionResponse, args: &UpdateCollection) -> Option<String> {
    let replaced = args.description.clone();
    replaced
        .or_else(|| current.description.clone())
        .filter(|_| !args.no_description)
}

/// Say what updating collection `slug` did, with the new slug a rename gave it.
fn updated_summary(slug: &str, updated: &ModelCollectionResponse) -> String {
    if updated.slug == slug {
        format!("Updated collection '{slug}'.")
    } else {
        format!(
            "Renamed collection '{slug}' to '{}'. Its slug is now '{}'.",
            updated.name, updated.slug
        )
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::commands::models::collections::sample;

    fn change(
        name: Option<&str>,
        description: Option<&str>,
        no_description: bool,
    ) -> UpdateCollection {
        UpdateCollection {
            collection: "qwen3.8-27b".into(),
            name: name.map(Into::into),
            description: description.map(Into::into),
            no_description,
        }
    }

    #[rstest]
    #[case::a_rename_keeps_the_description(
        change(Some("Qwen"), None, false),
        "Qwen",
        Some("Every fine-tune")
    )]
    #[case::a_description_keeps_the_name(
        change(None, Some("Fewer"), false),
        "Qwen3.8 27B",
        Some("Fewer")
    )]
    #[case::no_description_clears_it(change(None, None, true), "Qwen3.8 27B", None)]
    #[case::a_rename_and_a_description(
        change(Some("Qwen"), Some("Fewer"), false),
        "Qwen",
        Some("Fewer")
    )]
    fn given_a_change_when_building_the_request_then_what_it_does_not_name_is_kept(
        #[case] args: UpdateCollection,
        #[case] name: &str,
        #[case] description: Option<&str>,
    ) {
        let current = sample::collection(Some("Every fine-tune"));

        let request = update_request(&current, &args);

        assert_eq!(request.name, name);
        assert_eq!(request.description.as_deref(), description);
    }

    #[test]
    fn given_a_collection_without_a_description_when_clearing_it_then_it_stays_without_one() {
        let current = sample::collection(None);

        let request = update_request(&current, &change(None, None, true));

        assert_eq!(request.description, None);
    }

    #[test]
    fn given_a_rename_that_gave_a_new_slug_when_summing_it_up_then_the_new_slug_is_told() {
        let updated = sample::collection(None);

        let summary = updated_summary("qwen", &updated);

        assert!(summary.contains("'qwen3.8-27b'"), "{summary}");
    }

    #[test]
    fn given_an_update_that_kept_the_slug_when_summing_it_up_then_no_slug_is_told_as_new() {
        let updated = sample::collection(None);

        let summary = updated_summary("qwen3.8-27b", &updated);

        assert!(!summary.contains("now"), "{summary}");
    }
}
