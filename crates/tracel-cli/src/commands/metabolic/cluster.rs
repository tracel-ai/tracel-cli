use tracel_client::console::metabolic::{
    MetabolicCluster, MetabolicClusterKeyResponse, MetabolicNodeResponse, MetabolicProgramResponse,
    MintedMetabolicClusterKeyResponse,
};

use super::resource;
use crate::command::Project;
use crate::console::ProjectConsole;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::helpers::list_projects_hint;

/// The Metabolic cluster of a project, asked about on the Tracel Console.
pub struct ProjectCluster<'a> {
    console: ProjectConsole<'a>,
    cluster: MetabolicCluster,
    context: &'a CliContext,
}

impl<'a> ProjectCluster<'a> {
    /// Connect to the Tracel Console and find the cluster of `project`. A project without a
    /// cluster is not found.
    pub fn find(project: Project, context: &'a CliContext) -> anyhow::Result<Self> {
        let console = project.connect(context)?;
        let cluster = console
            .ask(|client, project| client.metabolic_cluster(&project.namespace, &project.name))?
            .ok_or_else(|| no_cluster(console.project(), context))?;
        Ok(Self {
            console,
            cluster,
            context,
        })
    }
}

impl ProjectCluster<'_> {
    pub fn project(&self) -> &Project {
        self.console.project()
    }

    pub fn name(&self) -> &str {
        self.cluster.name()
    }

    pub fn url(&self) -> &str {
        self.cluster.url()
    }

    pub fn nodes(&self) -> anyhow::Result<Vec<MetabolicNodeResponse>> {
        self.console.ask(|_, _| self.cluster.nodes())
    }

    pub fn programs(&self) -> anyhow::Result<Vec<MetabolicProgramResponse>> {
        self.console.ask(|_, _| self.cluster.programs())
    }

    pub fn keys(&self) -> anyhow::Result<Vec<MetabolicClusterKeyResponse>> {
        self.console.ask(|_, _| self.cluster.keys())
    }

    pub fn create_key(
        &self,
        name: &str,
        expires_at: Option<&str>,
    ) -> anyhow::Result<MintedMetabolicClusterKeyResponse> {
        self.console
            .ask(|_, _| self.cluster.create_key(name, expires_at))
    }

    /// Revoke `key`, which was found among the cluster's keys.
    pub fn revoke_key(&self, key: &MetabolicClusterKeyResponse) -> anyhow::Result<()> {
        self.console.find(resource::key(&key.name), |_, _| {
            self.cluster.revoke_key(&key.id)
        })
    }

    /// The one of `nodes` that `value` names, by id or by name. The Tracel Console has no
    /// route for a single node, so a miss is found out here.
    pub fn pick_node(
        &self,
        nodes: Vec<MetabolicNodeResponse>,
        value: &str,
    ) -> anyhow::Result<MetabolicNodeResponse> {
        pick(nodes, value, |node| &node.id, |node| &node.name)
            .ok_or_else(|| self.missing(resource::node(value)))
    }

    /// The one of `programs` that `value` names, by id or by name.
    pub fn pick_program(
        &self,
        programs: Vec<MetabolicProgramResponse>,
        value: &str,
    ) -> anyhow::Result<MetabolicProgramResponse> {
        pick(
            programs,
            value,
            |program| &program.id,
            |program| &program.name,
        )
        .ok_or_else(|| self.missing(resource::program(value)))
    }

    fn missing(&self, wanted: crate::console::Resource) -> anyhow::Error {
        wanted.missing_from(self.project(), self.context).into()
    }
}

/// The error for a `project` that holds no cluster.
fn no_cluster(project: &Project, context: &CliContext) -> CliError {
    CliError::new(
        ErrorKind::NotFound,
        format!("{project} has no Metabolic cluster."),
    )
    .with_hint(format!(
        "Pass --project with a Metabolic project. {}",
        list_projects_hint(context)
    ))
}

/// The one of `items` whose id is `value`, else the one named `value`.
fn pick<T>(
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

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::{ErrorReport, classify};
    use crate::helpers::ProjectSource;
    use crate::test_support::context;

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
        let project = Project {
            namespace: "acme".into(),
            name: "chat".into(),
            source: ProjectSource::Flag,
        };

        let error = anyhow::Error::new(no_cluster(&project, &context));

        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::NotFound);
        assert!(report.message.contains("acme/chat"), "{}", report.message);
        assert!(report.hint.unwrap().contains("`tracel project list`"));
    }
}
