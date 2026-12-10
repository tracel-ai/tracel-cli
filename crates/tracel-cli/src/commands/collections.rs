use std::io;

use clap::{ArgGroup, Args, Subcommand};
use serde::Serialize;
use tracel_client::console::model_catalog::request::ModelCatalogPageQuery;
use tracel_client::console::model_catalog::response::ModelCatalogModelPageResponse;
use tracel_client::console::model_collection::request::{
    CreateModelCollectionRequest, ModelCollectionPageQuery, UpdateModelCollectionRequest,
};
use tracel_client::console::model_collection::response::{
    ModelCollectionPageResponse, ModelCollectionReferenceResponse, ModelCollectionResponse,
};
use tracel_client::{ApiErrorCode, ClientError};

use crate::commands::login::get_client_and_login_if_needed;
use crate::commands::models::{alias_summary, latest_version};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::helpers::{
    Resource, file_model_into_collection, map_resource_error, resolve_namespace_project,
};
use crate::tools::tracel_config::TracelProject;
use crate::ui::{
    Declined, Details, Human, Layout, Outcome, Render, Table, Unanswered, counted, list_summary,
    when,
};

#[derive(Args, Debug)]
pub struct CollectionsArgs {
    #[command(subcommand)]
    pub command: CollectionsCommands,
}

impl CollectionsArgs {
    pub fn layout(&self) -> Layout {
        match &self.command {
            CollectionsCommands::Create(args) => {
                Layout::flow(format!("Create collection '{}'", args.name))
            }
            CollectionsCommands::Update(args) => {
                Layout::flow(format!("Update collection '{}'", args.collection))
            }
            CollectionsCommands::Delete(args) => {
                Layout::flow(format!("Delete collection '{}'", args.collection))
            }
            CollectionsCommands::Add(args) => Layout::flow(format!(
                "File {} into collection '{}'",
                models_named(&args.models),
                args.collection
            )),
            CollectionsCommands::Remove(args) => Layout::flow(format!(
                "Take {} out of collection '{}'",
                models_named(&args.models),
                args.collection
            )),
            _ => Layout::Read,
        }
    }
}

#[derive(Subcommand, Debug)]
pub enum CollectionsCommands {
    /// List the project's collections
    List(ListArgs),
    /// Show a collection
    Get(GetArgs),
    /// List a collection's models
    Models(ModelsArgs),
    /// Create a collection
    Create(CreateArgs),
    /// Rename a collection or change its description
    Update(UpdateArgs),
    /// Delete a collection, keeping its models in the project
    Delete(DeleteArgs),
    /// File models into a collection
    Add(AddArgs),
    /// Take models out of a collection
    Remove(RemoveArgs),
}

#[derive(Args, Debug)]
pub struct ListArgs {
    /// Show this page, counting from 0
    #[arg(long, value_name = "N")]
    pub page: Option<u32>,
    /// Show this many collections per page
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..))]
    pub limit: Option<u32>,
    /// Show only the collections whose name matches this text
    #[arg(long, value_name = "TEXT")]
    pub search: Option<String>,
}

#[derive(Args, Debug)]
pub struct GetArgs {
    /// Collection slug
    #[arg(value_name = "SLUG", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub collection: String,
}

#[derive(Args, Debug)]
pub struct ModelsArgs {
    /// Collection slug
    #[arg(value_name = "SLUG", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub collection: String,
    /// Show this page, counting from 0
    #[arg(long, value_name = "N")]
    pub page: Option<u32>,
    /// Show this many models per page
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..))]
    pub limit: Option<u32>,
    /// Show only the models whose name matches this text
    #[arg(long, value_name = "TEXT")]
    pub search: Option<String>,
}

#[derive(Args, Debug)]
pub struct CreateArgs {
    /// Collection name, from which the Tracel Console derives its slug
    #[arg(value_name = "NAME", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub name: String,
    /// Describe the collection
    #[arg(long, value_name = "TEXT")]
    pub description: Option<String>,
}

#[derive(Args, Debug)]
#[command(group(
    ArgGroup::new("change")
        .args(["name", "description", "no_description"])
        .multiple(true)
        .required(true)
))]
pub struct UpdateArgs {
    /// Collection slug
    #[arg(value_name = "SLUG", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub collection: String,
    /// Rename it, which gives it a new slug
    #[arg(long, value_name = "NAME", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub name: Option<String>,
    /// Replace its description
    #[arg(long, value_name = "TEXT", conflicts_with = "no_description")]
    pub description: Option<String>,
    /// Clear its description
    #[arg(long)]
    pub no_description: bool,
}

#[derive(Args, Debug)]
pub struct DeleteArgs {
    /// Collection slug
    #[arg(value_name = "SLUG", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub collection: String,
    /// Delete without asking
    #[arg(long, short = 'y')]
    pub yes: bool,
}

#[derive(Args, Debug)]
pub struct AddArgs {
    /// Collection slug
    #[arg(value_name = "SLUG", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub collection: String,
    /// Models to file into it, taking each out of the collection it is in
    #[arg(value_name = "MODEL", required = true, value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub models: Vec<String>,
}

#[derive(Args, Debug)]
pub struct RemoveArgs {
    /// Collection slug
    #[arg(value_name = "SLUG", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub collection: String,
    /// Models to take out of it, which stay in the project
    #[arg(value_name = "MODEL", required = true, value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub models: Vec<String>,
}

/// A page of a list and the search that chose it, to tell an empty project from a search
/// that matched nothing.
#[derive(Serialize)]
#[serde(transparent)]
struct SearchedPage<T> {
    page: T,
    #[serde(skip)]
    search: Option<String>,
}

#[derive(Serialize)]
struct CollectionDeleted {
    collection: String,
    deleted: bool,
}

#[derive(Serialize)]
struct ModelsFiled {
    collection: String,
    models: Vec<String>,
}

#[derive(Serialize)]
struct ModelsTakenOut {
    collection: String,
    taken_out: Vec<String>,
    in_no_collection: Vec<String>,
}

impl Render for SearchedPage<ModelCollectionPageResponse> {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["SLUG", "NAME", "MODELS", "CREATED AT"])
            .shrink("NAME")
            .rows(self.page.items.iter().map(|collection| {
                [
                    collection.slug.clone(),
                    collection.name.clone(),
                    collection.model_count.to_string(),
                    when(&collection.created_at),
                ]
            }))
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(list_summary(
            self.page.items.len(),
            self.page.total,
            ["collection", "collections"],
            &nothing_listed(
                self.search.as_deref(),
                "collections",
                "No collections in this project yet.",
            ),
        ))
    }
}

impl Render for SearchedPage<ModelCatalogModelPageResponse> {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["NAME", "VERSIONS", "LATEST", "ALIASES", "CREATED AT"])
            .shrink("ALIASES")
            .rows(self.page.items.iter().map(|model| {
                [
                    model.name.clone(),
                    model.version_count.to_string(),
                    latest_version(model.latest_version),
                    alias_summary(&model.aliases),
                    when(&model.created_at),
                ]
            }))
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(list_summary(
            self.page.items.len(),
            self.page.total,
            ["model", "models"],
            &nothing_listed(
                self.search.as_deref(),
                "models",
                "No models in this collection yet.",
            ),
        ))
    }
}

impl Render for ModelCollectionResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Details::new()
            .field("Name", &self.name)
            .optional("Description", self.description.as_ref())
            .field("Created at", when(&self.created_at))
            .field("Created by", &self.created_by.username)
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(format!(
            "Collection '{}' holds {}.",
            self.slug,
            counted(self.model_count, ["model", "models"])
        ))
    }
}

/// What an empty list says: `none_yet` without a search, else that nothing matched it.
fn nothing_listed(search: Option<&str>, plural: &str, none_yet: &str) -> String {
    match search {
        Some(search) => format!("No {plural} match '{search}'."),
        None => none_yet.to_string(),
    }
}

/// Name models in a sentence: "model 'weights'", or "3 models".
fn models_named(models: &[String]) -> String {
    match models {
        [model] => format!("model '{model}'"),
        models => counted(models.len() as u64, ["model", "models"]),
    }
}

pub fn handle_command(args: CollectionsArgs, context: CliContext) -> anyhow::Result<Outcome> {
    let project = resolve_namespace_project(&context)?.project;
    let (namespace, name) = (&project.namespace, &project.name);
    let client = || get_client_and_login_if_needed(&context);
    match args.command {
        CollectionsCommands::List(args) => {
            let page = client()?.list_model_collections(
                namespace,
                name,
                &ModelCollectionPageQuery {
                    page: args.page,
                    limit: args.limit,
                    search: args.search.clone(),
                },
            )?;
            Ok(SearchedPage {
                page,
                search: args.search,
            }
            .into())
        }
        CollectionsCommands::Get(args) => Ok(client()?
            .get_model_collection(namespace, name, &args.collection)
            .map_err(|error| {
                map_resource_error(
                    error,
                    namespace,
                    name,
                    Resource::Collection(&args.collection),
                )
            })?
            .into()),
        CollectionsCommands::Models(args) => {
            let page = client()?
                .list_model_collection_models(
                    namespace,
                    name,
                    &args.collection,
                    &ModelCatalogPageQuery {
                        page: args.page,
                        limit: args.limit,
                        search: args.search.clone(),
                        with_newest_ready_version: false,
                    },
                )
                .map_err(|error| {
                    map_resource_error(
                        error,
                        namespace,
                        name,
                        Resource::Collection(&args.collection),
                    )
                })?;
            Ok(SearchedPage {
                page,
                search: args.search,
            }
            .into())
        }
        CollectionsCommands::Create(args) => Ok(Outcome::data(create(args, &context, &project)?)),
        CollectionsCommands::Update(args) => Ok(Outcome::data(update(args, &context, &project)?)),
        CollectionsCommands::Delete(args) => Ok(Outcome::data(delete(args, &context, &project)?)),
        CollectionsCommands::Add(args) => Ok(Outcome::data(add(args, &context, &project)?)),
        CollectionsCommands::Remove(args) => Ok(Outcome::data(remove(args, &context, &project)?)),
    }
}

fn create(
    args: CreateArgs,
    context: &CliContext,
    project: &TracelProject,
) -> anyhow::Result<ModelCollectionResponse> {
    let (namespace, name) = (&project.namespace, &project.name);
    let collection = get_client_and_login_if_needed(context)?
        .create_model_collection(
            namespace,
            name,
            CreateModelCollectionRequest {
                name: args.name.clone(),
                description: args.description,
            },
        )
        .map_err(|error| {
            name_refusal(&error, namespace, name, &args.name)
                .map_or_else(|| error.into(), anyhow::Error::from)
        })?;
    context.terminal().outro(&format!(
        "Created collection '{}' with slug '{}'.",
        collection.name, collection.slug
    ));
    Ok(collection)
}

fn update(
    args: UpdateArgs,
    context: &CliContext,
    project: &TracelProject,
) -> anyhow::Result<ModelCollectionResponse> {
    let (namespace, name) = (&project.namespace, &project.name);
    let client = get_client_and_login_if_needed(context)?;
    let missing = |error| {
        map_resource_error(
            error,
            namespace,
            name,
            Resource::Collection(&args.collection),
        )
    };
    let current = client
        .get_model_collection(namespace, name, &args.collection)
        .map_err(missing)?;
    let request = update_request(&current, &args);
    let new_name = request.name.clone();
    let updated = client
        .update_model_collection(namespace, name, &args.collection, request)
        .map_err(|error| {
            name_refusal(&error, namespace, name, &new_name)
                .map_or_else(|| missing(error), anyhow::Error::from)
        })?;
    context
        .terminal()
        .outro(&updated_outcome(&args.collection, &updated));
    Ok(updated)
}

/// Build the request that changes what `args` asks for and keeps the rest of `current`,
/// since the Tracel Console replaces both the name and the description.
fn update_request(
    current: &ModelCollectionResponse,
    args: &UpdateArgs,
) -> UpdateModelCollectionRequest {
    UpdateModelCollectionRequest {
        name: args.name.clone().unwrap_or_else(|| current.name.clone()),
        description: if args.no_description {
            None
        } else {
            args.description
                .clone()
                .or_else(|| current.description.clone())
        },
    }
}

/// Say what updating collection `slug` did, with the new slug a rename gave it.
fn updated_outcome(slug: &str, updated: &ModelCollectionResponse) -> String {
    if updated.slug == slug {
        format!("Updated collection '{slug}'.")
    } else {
        format!(
            "Renamed collection '{slug}' to '{}'. Its slug is now '{}'.",
            updated.name, updated.slug
        )
    }
}

/// Explain why the Tracel Console refused `name` for a collection: another collection of
/// the project has the slug it gives, or it gives no valid slug. None for any other error.
fn name_refusal(
    error: &ClientError,
    namespace: &str,
    project: &str,
    name: &str,
) -> Option<CliError> {
    let ClientError::ApiError { body, .. } = error else {
        return None;
    };
    match body.code {
        ApiErrorCode::ModelCollectionConflict => Some(
            CliError::new(
                ErrorKind::Conflict,
                format!(
                    "Another collection in {namespace}/{project} already has the slug that '{name}' gives."
                ),
            )
            .with_hint(
                "Choose another name. List collections with `tracel collections list`.",
            ),
        ),
        ApiErrorCode::InvalidModelCollectionName => Some(CliError::new(
            ErrorKind::Usage,
            format!("Can't name a collection '{name}': {}", body.message),
        )),
        _ => None,
    }
}

/// Delete collection `args.collection` once the user agrees.
fn delete(
    args: DeleteArgs,
    context: &CliContext,
    project: &TracelProject,
) -> anyhow::Result<CollectionDeleted> {
    let (terminal, slug) = (context.terminal(), &args.collection);
    if !args.yes {
        let confirmed = terminal.confirm(
            "Delete it? Its models stay in the project, outside any collection.",
            false,
            Unanswered::new(
                format!("Deleting collection '{slug}' needs confirmation."),
                "Pass --yes to delete without asking.",
            ),
        )?;
        if !confirmed {
            return Err(Declined::new(format!("Collection '{slug}' was not deleted.")).into());
        }
    }
    get_client_and_login_if_needed(context)?
        .delete_model_collection(&project.namespace, &project.name, slug)
        .map_err(|error| {
            map_resource_error(
                error,
                &project.namespace,
                &project.name,
                Resource::Collection(slug),
            )
        })?;
    terminal.outro(&format!(
        "Deleted collection '{slug}'. Its models stay in the project, outside any collection."
    ));
    Ok(CollectionDeleted {
        collection: args.collection,
        deleted: true,
    })
}

/// File each model into the collection, in order, once the collection is known to exist.
fn add(
    args: AddArgs,
    context: &CliContext,
    project: &TracelProject,
) -> anyhow::Result<ModelsFiled> {
    let (namespace, name) = (&project.namespace, &project.name);
    let client = get_client_and_login_if_needed(context)?;
    client
        .get_model_collection(namespace, name, &args.collection)
        .map_err(|error| {
            map_resource_error(
                error,
                namespace,
                name,
                Resource::Collection(&args.collection),
            )
        })?;
    for model in &args.models {
        file_model_into_collection(context, &client, namespace, name, model, &args.collection)?;
    }
    context.terminal().outro(&format!(
        "Filed {} into collection '{}'.",
        counted(args.models.len() as u64, ["model", "models"]),
        args.collection
    ));
    Ok(ModelsFiled {
        collection: args.collection,
        models: args.models,
    })
}

/// What taking a model out of a collection takes.
enum Removal {
    TakeOut,
    NothingToDo,
}

/// Decide what taking `model` out of collection `slug` takes, from the collection it is
/// in now. A model in another collection is refused.
fn removal(
    slug: &str,
    model: &str,
    collection: Option<&ModelCollectionReferenceResponse>,
) -> Result<Removal, CliError> {
    match collection {
        None => Ok(Removal::NothingToDo),
        Some(collection) if collection.slug == slug => Ok(Removal::TakeOut),
        Some(collection) => Err(CliError::new(
            ErrorKind::Usage,
            format!(
                "Model '{model}' is in collection '{}', not '{slug}', so nothing was taken out.",
                collection.slug
            ),
        )
        .with_hint(format!(
            "Take it out of its collection with `tracel collections remove {} {model}`.",
            collection.slug
        ))),
    }
}

/// Take each model out of the collection, once every one of them is known to be in it or
/// in none.
fn remove(
    args: RemoveArgs,
    context: &CliContext,
    project: &TracelProject,
) -> anyhow::Result<ModelsTakenOut> {
    let (namespace, name) = (&project.namespace, &project.name);
    let (terminal, slug) = (context.terminal(), &args.collection);
    let client = get_client_and_login_if_needed(context)?;
    let missing_model =
        |model: &str, error| map_resource_error(error, namespace, name, Resource::Model(model));
    let removals = args
        .models
        .iter()
        .map(|model| -> anyhow::Result<Removal> {
            let found = client
                .get_model(namespace, name, model)
                .map_err(|error| missing_model(model, error))?;
            Ok(removal(slug, model, found.collection.as_ref())?)
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    let (mut taken_out, mut in_no_collection) = (Vec::new(), Vec::new());
    for (model, removal) in args.models.iter().zip(removals) {
        match removal {
            Removal::TakeOut => {
                client
                    .remove_model_from_collection(namespace, name, model)
                    .map_err(|error| missing_model(model, error))?;
                terminal.step(&format!("Took model '{model}' out of collection '{slug}'"));
                taken_out.push(model.clone());
            }
            Removal::NothingToDo => {
                terminal.step(&format!(
                    "Model '{model}' is in no collection, so there is nothing to do"
                ));
                in_no_collection.push(model.clone());
            }
        }
    }
    terminal.outro(&format!(
        "Took {} out of collection '{slug}'.",
        counted(taken_out.len() as u64, ["model", "models"])
    ));
    Ok(ModelsTakenOut {
        collection: args.collection,
        taken_out,
        in_no_collection,
    })
}
