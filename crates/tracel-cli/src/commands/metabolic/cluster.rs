use tracel_client::console::metabolic::MetabolicCluster;

use crate::command::Project;
use crate::console::{ProjectConsole, Resource};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};

/// Find the cluster of the project `console` asks about.
pub fn find_cluster(
    console: &ProjectConsole,
    context: &CliContext,
) -> anyhow::Result<MetabolicCluster> {
    console
        .ask(|client, project| client.metabolic_cluster(&project.namespace, &project.name))?
        .ok_or_else(|| no_cluster(console.project(), context).into())
}

/// Build the error for a `project` that holds no cluster.
fn no_cluster(project: &Project, context: &CliContext) -> CliError {
    CliError::new(
        ErrorKind::NotFound,
        format!("{project} has no Metabolic cluster."),
    )
    .with_hint(format!(
        "Pass --project with a Metabolic project. List your projects with `{}`.",
        context.console_command(&["project", "list"])
    ))
}

/// The one of `items` whose id is `value`, else the one named `value`.
pub fn pick<T>(
    items: Vec<T>,
    value: &str,
    id: impl Fn(&T) -> &str,
    name: impl Fn(&T) -> &str,
) -> Option<T> {
    let position = items
        .iter()
        .position(|item| id(item) == value)
        .or_else(|| items.iter().position(|item| name(item) == value))?;
    items.into_iter().nth(position)
}

pub fn node(value: &str) -> Resource {
    Resource {
        codes: Vec::new(),
        name: format!("node '{value}'"),
        plural: "nodes",
        listed_by: ["metabolic", "nodes", "list"].map(String::from).into(),
        within: None,
    }
}

pub fn program(value: &str) -> Resource {
    Resource {
        codes: Vec::new(),
        name: format!("program '{value}'"),
        plural: "programs",
        listed_by: ["metabolic", "programs", "list"].map(String::from).into(),
        within: None,
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::{ErrorReport, classify};
    use crate::helpers::ProjectSource;
    use crate::test_support::{context, parse};

    fn chat() -> Project {
        Project {
            namespace: "acme".into(),
            name: "chat".into(),
            source: ProjectSource::Flag,
        }
    }

    #[rstest]
    #[case::by_id("n-2", Some(("n-2", "gpu-2")))]
    #[case::by_name("gpu-2", Some(("n-2", "gpu-2")))]
    #[case::neither("gpu-9", None)]
    #[case::an_id_before_a_name("gpu-1", Some(("gpu-1", "gpu-3")))]
    fn given_items_when_picking_one_by_a_value_then_its_id_matches_before_its_name(
        #[case] value: &str,
        #[case] expected: Option<(&str, &str)>,
    ) {
        let items = vec![("n-1", "gpu-1"), ("n-2", "gpu-2"), ("gpu-1", "gpu-3")];

        let picked = pick(items, value, |item| item.0, |item| item.1);

        assert_eq!(picked, expected);
    }

    #[test]
    fn given_a_project_without_a_cluster_when_saying_so_then_it_is_not_found_and_names_a_command() {
        let context = context(&["--project", "acme/chat"]);

        let error = anyhow::Error::new(no_cluster(&chat(), &context));

        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::NotFound);
        assert!(report.message.contains("acme/chat"), "{}", report.message);
        assert!(report.hint.unwrap().contains("`tracel project list`"));
    }

    #[rstest]
    #[case::node(node("gpu-1"))]
    #[case::program(program("support"))]
    fn given_a_resource_of_the_cluster_when_its_error_says_how_to_list_them_then_tracel_has_that_command(
        #[case] resource: Resource,
    ) {
        let listed = parse(&resource.list_command());

        assert!(listed.is_ok(), "{:?}", listed.err());
    }
}
