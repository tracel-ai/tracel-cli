use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;

use super::resource::collection;
use crate::command::{Command, Confirmation, Effect, Project, Question};
use crate::context::CliContext;
use crate::ui::{FlowResult, Layout};

/// Delete a collection, keeping its models in the project
#[derive(Args, Debug)]
#[command(mut_arg("yes", |yes| yes.help("Delete without asking")))]
pub struct DeleteCollection {
    /// Collection slug
    #[arg(value_name = "SLUG", value_parser = NonEmptyStringValueParser::new())]
    pub collection: String,
    #[command(flatten)]
    pub confirmation: Confirmation,
}

#[derive(Serialize)]
pub struct CollectionDeleted {
    pub collection: String,
    pub deleted: bool,
}

impl Command for DeleteCollection {
    const NAME: &'static str = "delete";
    const EFFECT: Effect = Effect::Destroy;
    const RETURNS: &'static str = "The `collection` and whether it was `deleted`.";
    type Scope = Project;
    type Output = FlowResult<CollectionDeleted>;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Delete collection '{}'", self.collection))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let slug = self.collection;
        self.confirmation.ask(context.terminal(), question(&slug))?;
        let console = project.connect(context)?;
        console.find(collection(&slug), |client, project| {
            client.delete_model_collection(&project.namespace, &project.name, &slug)
        })?;
        let summary = format!(
            "Deleted collection '{slug}'. Its models stay in the project, outside any collection."
        );
        Ok(FlowResult::new(
            CollectionDeleted {
                collection: slug,
                deleted: true,
            },
            summary,
        ))
    }
}

fn question(slug: &str) -> Question {
    Question {
        text: "Delete it? Its models stay in the project, outside any collection.".into(),
        action: format!("Deleting collection '{slug}'"),
        verb: "delete",
        declined: format!("Collection '{slug}' was not deleted."),
    }
}
