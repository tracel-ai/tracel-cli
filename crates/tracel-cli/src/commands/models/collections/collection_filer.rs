use clap::Args;
use clap::builder::NonEmptyStringValueParser;

use super::get::read_collection;
use crate::commands::models::model;
use crate::console::ProjectConsole;
use crate::context::CliContext;

/// What a command that sends a version to a model does about the model's collection: the
/// `--collection` flag.
#[derive(Args, Debug)]
pub struct CollectionFiler {
    /// File the model into this collection first
    #[arg(long, value_name = "SLUG", value_parser = NonEmptyStringValueParser::new())]
    collection: Option<String>,
}

impl CollectionFiler {
    /// Fail now, before anything is created or sent, when there is a collection to file the
    /// model into and the Tracel Console doesn't have it.
    pub fn check(&self, console: &ProjectConsole) -> anyhow::Result<()> {
        self.collection
            .as_deref()
            .map_or(Ok(()), |slug| read_collection(console, slug).map(drop))
    }

    /// File model `model_name` into the collection, if there is one.
    pub fn file(
        &self,
        console: &ProjectConsole,
        model_name: &str,
        context: &CliContext,
    ) -> anyhow::Result<()> {
        let Some(slug) = self.collection.as_deref() else {
            return Ok(());
        };
        file_model(console, model_name, slug)?;
        context.terminal().step(&format!(
            "Filed model '{model_name}' into collection '{slug}'"
        ));
        Ok(())
    }
}

/// File `model_name` into collection `slug`, taking it out of the one it was in.
pub fn file_model(console: &ProjectConsole, model_name: &str, slug: &str) -> anyhow::Result<()> {
    console.find(model(model_name), |client, project| {
        client.move_model_to_collection(&project.namespace, &project.name, model_name, slug)
    })
}
