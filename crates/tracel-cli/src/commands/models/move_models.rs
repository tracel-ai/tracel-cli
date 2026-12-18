use std::collections::HashSet;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;
use tracel_client::console::model::response::ModelResponse;

use super::collections::{file_model, read_collection};
use super::get::read_model;
use super::resource::model;
use crate::command::{Command, Effect, Project};
use crate::console::ProjectConsole;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::{FlowResult, Layout, counted};

/// Move models into a collection, or out of the one they are in
///
/// A collection is a folder of a project's models, and a model is in at most one, so moving
/// a model into a collection takes it out of the one it was in.
///
/// The collection and every model are checked before any model moves, so a name the Tracel
/// Console doesn't have moves nothing. A model that is already where it should be stays, and
/// the output says so for each.
#[derive(Args, Debug)]
pub struct MoveModels {
    /// Models to move, followed by the slug of the collection to move them into
    #[arg(value_name = "MODEL", required = true, value_parser = NonEmptyStringValueParser::new())]
    pub names: Vec<String>,
    /// Take the models out of their collection, so that every name is a model
    #[arg(long)]
    pub out: bool,
}

/// Where the models of a move end up.
#[derive(Debug, PartialEq)]
pub enum Destination {
    Collection(String),
    Out,
}

/// The models to move and where they go.
#[derive(Debug, PartialEq)]
pub struct MoveRequest {
    pub models: Vec<String>,
    pub destination: Destination,
}

/// Said when the last of several names is no model under `--out`: without `--out` that name
/// would be the slug of a collection.
const OUT_HINT: &str =
    "With --out every name is a model. To move models into a collection, leave out --out.";

impl MoveRequest {
    fn is_last_of_several_out(&self, name: &str) -> bool {
        self.destination == Destination::Out
            && self.models.len() > 1
            && self.models.last().is_some_and(|last| last == name)
    }

    /// Read model `name`. The one that `--out` may have made out of a collection's slug is
    /// asked for by `look_for`, so that its absence is told with what `--out` means. It is
    /// never the first model read, so a project that is missing is told by an earlier read.
    fn read(
        &self,
        console: &ProjectConsole,
        name: &str,
        context: &CliContext,
    ) -> anyhow::Result<ModelResponse> {
        if !self.is_last_of_several_out(name) {
            return read_model(console, name);
        }
        console
            .look_for(|client, project| client.get_model(&project.namespace, &project.name, name))?
            .ok_or_else(|| missing_last_out(name, console.project(), context).into())
    }
}

fn missing_last_out(name: &str, project: &Project, context: &CliContext) -> CliError {
    model(name)
        .missing_from(project, context)
        .with_more_hint(OUT_HINT)
}

/// What a move did to one model, or will do: the collection it was in and the one it is in
/// afterwards, each `None` for no collection.
#[derive(Debug, PartialEq, Serialize)]
pub struct ModelMoved {
    pub model: String,
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Serialize)]
pub struct ModelsMoved {
    pub models: Vec<ModelMoved>,
}

impl Command for MoveModels {
    const NAME: &'static str = "move";
    const EFFECT: Effect = Effect::Write;
    const RETURNS: &'static str = "The `models` it moved, each with its `model`, the collection it was `from` and the one it went `to`, which is null for none.";
    type Scope = Project;
    type Output = FlowResult<ModelsMoved>;

    fn layout(&self) -> Layout {
        Layout::flow(if self.out {
            "Take models out of their collection"
        } else {
            "Move models into a collection"
        })
    }

    fn check(&self) -> Result<(), CliError> {
        self.request().map(drop)
    }

    /// Nothing moves until the collection and every model are known to exist, so that a name
    /// that is not theirs leaves the models where they are.
    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let request = self.request()?;
        let console = project.connect(context)?;
        request.destination.check(&console)?;
        let found = request
            .models
            .iter()
            .map(|name| request.read(&console, name, context))
            .collect::<anyhow::Result<Vec<_>>>()?;
        let moved: Vec<ModelMoved> = found
            .iter()
            .map(|model| movement(model, &request.destination))
            .collect();
        for movement in &moved {
            carry_out(&console, movement)?;
            context.terminal().step(&said(movement));
        }
        let summary = summary(&request.destination, &moved);
        Ok(FlowResult::new(ModelsMoved { models: moved }, summary))
    }
}

impl MoveModels {
    /// Read the models and where they go from the names given, which end with the slug of the
    /// collection unless `--out` says they go out of theirs.
    pub fn request(&self) -> Result<MoveRequest, CliError> {
        let mut names = self.names.clone();
        let destination = if self.out {
            Destination::Out
        } else {
            Destination::Collection(names.pop().unwrap_or_default())
        };
        let models = unique(names);
        if models.is_empty() {
            return Err(CliError::new(
                ErrorKind::Usage,
                "Name the models and then the collection to move them into, or pass --out to take them out of their collection.",
            ));
        }
        Ok(MoveRequest {
            models,
            destination,
        })
    }
}

/// The names without one that came before, so that a model named twice moves once.
fn unique(names: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    names
        .into_iter()
        .filter(|name| seen.insert(name.clone()))
        .collect()
}

impl Destination {
    /// The slug of the collection the models go into, or `None` when they go out of theirs.
    fn slug(&self) -> Option<&str> {
        match self {
            Self::Collection(slug) => Some(slug),
            Self::Out => None,
        }
    }

    /// Fail now when the collection the models go into is not the Tracel Console's.
    fn check(&self, console: &ProjectConsole) -> anyhow::Result<()> {
        match self {
            Self::Collection(slug) => read_collection(console, slug).map(drop),
            Self::Out => Ok(()),
        }
    }
}

/// What moving `model` to `destination` does to it.
fn movement(model: &ModelResponse, destination: &Destination) -> ModelMoved {
    ModelMoved {
        model: model.name.clone(),
        from: model
            .collection
            .as_ref()
            .map(|collection| collection.slug.clone()),
        to: destination.slug().map(String::from),
    }
}

/// Move the model as `movement` says, when it changes collection.
fn carry_out(console: &ProjectConsole, movement: &ModelMoved) -> anyhow::Result<()> {
    if movement.from == movement.to {
        return Ok(());
    }
    match &movement.to {
        Some(slug) => file_model(console, &movement.model, slug),
        None => take_out(console, &movement.model),
    }
}

fn take_out(console: &ProjectConsole, model_name: &str) -> anyhow::Result<()> {
    console.find(model(model_name), |client, project| {
        client.remove_model_from_collection(&project.namespace, &project.name, model_name)
    })
}

/// Say what happened to the model.
fn said(movement: &ModelMoved) -> String {
    let model = &movement.model;
    match (movement.from.as_deref(), movement.to.as_deref()) {
        (None, None) => format!("Model '{model}' is in no collection already"),
        (Some(from), Some(to)) if from == to => {
            format!("Model '{model}' is already in collection '{to}'")
        }
        (None, Some(to)) => format!("Moved model '{model}' into collection '{to}'"),
        (Some(from), Some(to)) => {
            format!("Moved model '{model}' from collection '{from}' into collection '{to}'")
        }
        (Some(from), None) => format!("Took model '{model}' out of collection '{from}'"),
    }
}

/// Sum up the move, counting the models that changed collection.
fn summary(destination: &Destination, moved: &[ModelMoved]) -> String {
    let changed = moved.iter().filter(|model| model.from != model.to).count();
    let models = counted(changed as u64, ["model", "models"]);
    match (changed, destination) {
        (0, _) => "Nothing to move: every model is already there.".into(),
        (_, Destination::Collection(slug)) => format!("Moved {models} into collection '{slug}'."),
        (_, Destination::Out) => format!("Took {models} out of their collections."),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::commands::models::sample;
    use crate::error::{ErrorReport, classify};
    use crate::test_support::{arguments, context};
    use crate::workspace::ProjectSource;

    fn request(args: &[&str]) -> Result<MoveRequest, CliError> {
        arguments::<MoveModels>(args).request()
    }

    const DEMO: [&str; 3] = ["--project", "alice/demo", "--dev"];

    fn demo() -> Project {
        Project {
            namespace: "alice".into(),
            name: "demo".into(),
            source: ProjectSource::Flag,
        }
    }

    fn collection(slug: &str) -> Destination {
        Destination::Collection(slug.into())
    }

    #[test]
    fn given_models_and_a_collection_when_reading_the_request_then_the_last_name_is_the_collection()
    {
        let moving = request(&["weights", "tokenizer", "qwen"]).unwrap();

        assert_eq!(moving.models, ["weights", "tokenizer"]);
        assert_eq!(moving.destination, collection("qwen"));
    }

    #[test]
    fn given_out_when_reading_the_request_then_every_name_is_a_model() {
        let moving = request(&["weights", "tokenizer", "--out"]).unwrap();

        assert_eq!(moving.models, ["weights", "tokenizer"]);
        assert_eq!(moving.destination, Destination::Out);
    }

    #[test]
    fn given_one_name_and_no_out_when_reading_the_request_then_it_asks_for_a_collection() {
        let error = request(&["weights"]).unwrap_err();

        assert_eq!(error.kind, ErrorKind::Usage);
    }

    #[test]
    fn given_one_name_and_no_out_when_checking_the_arguments_then_it_is_refused_before_any_project_is_looked_for()
     {
        let checked = arguments::<MoveModels>(&["weights"]).check();

        assert_eq!(checked.unwrap_err().kind, ErrorKind::Usage);
    }

    #[rstest]
    #[case::the_last_of_several_out(&["weights", "qwen", "--out"], "qwen", true)]
    #[case::the_last_of_several_once_deduplicated(&["weights", "qwen", "qwen", "--out"], "qwen", true)]
    #[case::the_first_of_several_out(&["weights", "qwen", "--out"], "weights", false)]
    #[case::the_only_one_out(&["qwen", "--out"], "qwen", false)]
    #[case::the_last_of_several_into_a_collection(&["weights", "tokenizer", "qwen"], "tokenizer", false)]
    fn given_a_name_when_asking_whether_it_is_the_last_of_several_out_then_only_that_one_is(
        #[case] args: &[&str],
        #[case] name: &str,
        #[case] is_last_out: bool,
    ) {
        let moving = request(args).unwrap();

        assert_eq!(moving.is_last_of_several_out(name), is_last_out);
    }

    #[test]
    fn given_the_last_model_out_is_missing_when_building_its_error_then_the_hint_says_what_out_means_after_the_list()
     {
        let error = missing_last_out("qwen", &demo(), &context(&DEMO)).into();

        let hint = ErrorReport::new(&error).hint.unwrap();

        assert!(
            hint.starts_with("List models with `tracel models list"),
            "{hint}"
        );
        assert!(hint.ends_with(OUT_HINT), "{hint}");
    }

    #[test]
    fn given_the_last_model_out_is_missing_when_building_its_error_then_it_is_the_not_found_of_any_model()
     {
        let context = context(&DEMO);
        let error = missing_last_out("qwen", &demo(), &context).into();
        let plain = model("qwen").missing_from(&demo(), &context).into();

        let report = ErrorReport::new(&error);

        assert_eq!(classify(&error), ErrorKind::NotFound);
        assert_eq!(report.message, ErrorReport::new(&plain).message);
    }

    #[test]
    fn given_a_model_named_twice_when_reading_the_request_then_it_moves_once() {
        let moving = request(&["weights", "weights", "qwen"]).unwrap();

        assert_eq!(moving.models, ["weights"]);
    }

    #[test]
    fn given_a_collection_named_like_a_model_when_reading_the_request_then_it_is_still_the_last_name()
     {
        let moving = request(&["weights", "qwen", "weights"]).unwrap();

        assert_eq!(moving.models, ["weights", "qwen"]);
        assert_eq!(moving.destination, collection("weights"));
    }

    #[rstest]
    #[case::into_a_collection(None, collection("qwen"), None, Some("qwen"))]
    #[case::between_collections(Some("llama"), collection("qwen"), Some("llama"), Some("qwen"))]
    #[case::out_of_a_collection(Some("llama"), Destination::Out, Some("llama"), None)]
    #[case::into_the_one_it_is_in(Some("qwen"), collection("qwen"), Some("qwen"), Some("qwen"))]
    #[case::out_of_none(None, Destination::Out, None, None)]
    fn given_the_collection_a_model_is_in_when_moving_it_then_the_movement_is_from_that_one_to_where_it_goes(
        #[case] current: Option<&str>,
        #[case] destination: Destination,
        #[case] from: Option<&str>,
        #[case] to: Option<&str>,
    ) {
        let model = sample::model("weights", current);

        let moved = movement(&model, &destination);

        assert_eq!(moved.from.as_deref(), from);
        assert_eq!(moved.to.as_deref(), to);
    }

    #[rstest]
    #[case::into_a_collection(None, Some("qwen"), &["Moved", "into collection 'qwen'"])]
    #[case::between_collections(Some("llama"), Some("qwen"), &["Moved", "'llama'", "'qwen'"])]
    #[case::out_of_a_collection(Some("llama"), None, &["Took", "out of collection 'llama'"])]
    #[case::already_there(Some("qwen"), Some("qwen"), &["already in collection 'qwen'"])]
    #[case::already_out(None, None, &["no collection already"])]
    fn given_a_movement_when_saying_it_then_each_kind_is_told_apart(
        #[case] from: Option<&str>,
        #[case] to: Option<&str>,
        #[case] words: &[&str],
    ) {
        let movement = ModelMoved {
            model: "weights".into(),
            from: from.map(Into::into),
            to: to.map(Into::into),
        };

        let text = said(&movement);

        assert!(text.contains("'weights'"), "{text}");
        assert!(words.iter().all(|word| text.contains(word)), "{text}");
    }

    #[rstest]
    #[case::into_a_collection(
        collection("qwen"),
        Some("qwen"),
        "Moved 1 model into collection 'qwen'"
    )]
    #[case::out(Destination::Out, None, "Took 1 model out of their collections")]
    fn given_one_model_that_changed_collection_when_summing_up_then_the_move_is_told(
        #[case] destination: Destination,
        #[case] to: Option<&str>,
        #[case] expected: &str,
    ) {
        let moved = [ModelMoved {
            model: "weights".into(),
            from: Some("llama".into()),
            to: to.map(Into::into),
        }];

        let summary = summary(&destination, &moved);

        assert!(summary.contains(expected), "{summary}");
    }

    #[test]
    fn given_models_that_are_all_where_they_go_when_summing_up_then_nothing_is_said_to_have_moved()
    {
        let moved = [ModelMoved {
            model: "weights".into(),
            from: Some("qwen".into()),
            to: Some("qwen".into()),
        }];

        let summary = summary(&collection("qwen"), &moved);

        assert!(summary.contains("Nothing to move"), "{summary}");
    }
}
