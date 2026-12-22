use tracel_client::console::metabolic::{
    IssuedMetabolicNodeEnrollmentTokenResponse, MetabolicCluster, MetabolicClusterKeyResponse,
    MetabolicListedNodeBenchResponse, MetabolicLogPageResponse, MetabolicLogQuery,
    MetabolicNodeBenchResponse, MetabolicNodeBenchWithReportResponse,
    MetabolicNodeEnrollmentTokenResponse, MetabolicNodeResponse, MetabolicProgramResponse,
    MetabolicTuningResponse, MintedMetabolicClusterKeyResponse, NodeStatus,
};
use uuid::Uuid;

use super::keys::ListKeys;
use super::resource;
use crate::command::Project;
use crate::commands::projects::CreateProject;
use crate::console::{ProjectConsole, list_projects_hint, listed_page, page_request};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::{Listed, Page, when};

/// How many benches the Tracel Console gives in one page, at most.
pub const BENCHES_PER_PAGE_MOST: u32 = 50;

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

    /// Issue the token that lets a machine enroll as the node `name`.
    pub fn issue_enrollment_token(
        &self,
        name: &str,
    ) -> anyhow::Result<IssuedMetabolicNodeEnrollmentTokenResponse> {
        self.console
            .ask(|_, _| self.cluster.issue_node_enrollment_token(name))
    }

    /// The enrollment token `id`, which was issued for this cluster, as it stands.
    pub fn enrollment_token(
        &self,
        id: &str,
    ) -> anyhow::Result<MetabolicNodeEnrollmentTokenResponse> {
        self.console
            .ask(|_, _| self.cluster.node_enrollment_token(id))
    }

    /// Rename `node`, which was found among the cluster's nodes.
    pub fn rename_node(&self, node: &MetabolicNodeResponse, name: &str) -> anyhow::Result<()> {
        self.console.find(resource::node(&node.name), |_, _| {
            self.cluster.rename_node(&node.id, name)
        })
    }

    /// Ask `node`, which was found among the cluster's nodes, to move to its newest release,
    /// and read the cluster's nodes as they are after.
    pub fn upgrade_node(
        &self,
        node: &MetabolicNodeResponse,
    ) -> anyhow::Result<Vec<MetabolicNodeResponse>> {
        self.console.find(resource::node(&node.name), |_, _| {
            self.cluster.upgrade_node(&node.id)
        })
    }

    /// Take every program off `node`, which was found among the cluster's nodes.
    pub fn unload_node(&self, node: &MetabolicNodeResponse) -> anyhow::Result<()> {
        self.console
            .find(resource::node(&node.name), |_, _| {
                self.cluster.unload_node(node)
            })
            .map(drop)
    }

    /// Revoke `node`, which was found among the cluster's nodes.
    pub fn revoke_node(&self, node: &MetabolicNodeResponse) -> anyhow::Result<()> {
        self.console.find(resource::node(&node.name), |_, _| {
            self.cluster.revoke_node(&node.id)
        })
    }

    /// Order a bench of `node`, which was found among the cluster's nodes.
    pub fn start_bench(
        &self,
        node: &MetabolicNodeResponse,
    ) -> anyhow::Result<MetabolicNodeBenchResponse> {
        self.console.find(resource::node(&node.name), |_, _| {
            self.cluster.start_bench(&node.id)
        })
    }

    /// `page` of the cluster's benches, newest first.
    pub fn benches(&self, page: Page) -> anyhow::Result<Listed<MetabolicListedNodeBenchResponse>> {
        let answer = self
            .console
            .ask(|_, _| self.cluster.benches(page_request(page)))?;
        Ok(listed_page(answer, page, "benches")?)
    }

    /// The cluster's benches, newest first, a page at a time. A page is read only when the one
    /// before it has been taken, and the last one ends the pages.
    pub fn bench_pages(
        &self,
    ) -> impl Iterator<Item = anyhow::Result<Listed<MetabolicListedNodeBenchResponse>>> + '_ {
        let mut next = Some(Page {
            page: 0,
            limit: BENCHES_PER_PAGE_MOST,
        });
        std::iter::from_fn(move || {
            let page = next.take()?;
            let listed = self.benches(page);
            next = listed
                .as_ref()
                .ok()
                .filter(|listed| !listed.is_last())
                .map(|_| Page {
                    page: page.page + 1,
                    ..page
                });
            Some(listed)
        })
    }

    /// The bench `id`, with its report once it has arrived.
    pub fn bench(&self, id: &str) -> anyhow::Result<MetabolicNodeBenchWithReportResponse> {
        self.console
            .find(resource::bench(id), |_, _| self.cluster.bench(id))
    }

    pub fn programs(&self) -> anyhow::Result<Vec<MetabolicProgramResponse>> {
        self.console.ask(|_, _| self.cluster.programs())
    }

    /// The page of the cluster's log that `query` asks for, newest line first. It is empty
    /// before a node first writes to the log.
    pub fn logs(&self, query: &MetabolicLogQuery) -> anyhow::Result<MetabolicLogPageResponse> {
        self.console.ask(|_, _| self.cluster.logs(query))
    }

    /// The lines `query` asks for, newest first, a page at a time, starting at its offset. A
    /// page is read only when the one before it has been taken, and the last one ends the
    /// pages.
    pub fn log_pages(
        &self,
        mut query: MetabolicLogQuery,
    ) -> impl Iterator<Item = anyhow::Result<MetabolicLogPageResponse>> + '_ {
        let mut next = Some(query.offset);
        std::iter::from_fn(move || {
            query.offset = next.take()?;
            let page = self.logs(&query);
            next = page
                .as_ref()
                .ok()
                .filter(|page| page.has_more)
                .and_then(|page| page.next_cursor);
            Some(page)
        })
    }

    /// The tunings that loads of the cluster's programs built, newest first.
    pub fn tunings(&self) -> anyhow::Result<Vec<MetabolicTuningResponse>> {
        self.console.ask(|_, _| self.cluster.tunings())
    }

    /// The database that tuning `id`, which was found among the cluster's tunings, holds the
    /// tunes in.
    pub fn download_tuning(&self, id: Uuid) -> anyhow::Result<Vec<u8>> {
        self.console
            .find(resource::tuning(&id.to_string()), |_, _| {
                self.cluster.download_tuning(id)
            })
    }

    /// Delete tuning `id`, which was found among the cluster's tunings, for the whole
    /// organization.
    pub fn delete_tuning(&self, id: Uuid) -> anyhow::Result<()> {
        self.console
            .find(resource::tuning(&id.to_string()), |_, _| {
                self.cluster.delete_tuning(id)
            })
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
        find_node(nodes, value).ok_or_else(|| self.missing(resource::node(value)))
    }

    /// The one of `nodes` that `value` names, as [`pick_node`](Self::pick_node) does, to
    /// change it. A node that was revoked can't be changed.
    pub fn pick_changeable(
        &self,
        nodes: Vec<MetabolicNodeResponse>,
        value: &str,
    ) -> anyhow::Result<MetabolicNodeResponse> {
        let node = self.pick_node(nodes, value)?;
        refuse_revoked(&node)?;
        Ok(node)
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

    /// Fail as a tuning that is not found unless `tunings` holds the one with id `id`. The
    /// Tracel Console has no route for a single tuning, so a miss is found out here.
    pub fn require_tuning(
        &self,
        tunings: &[MetabolicTuningResponse],
        id: Uuid,
    ) -> anyhow::Result<()> {
        match tunings.iter().any(|tuning| tuning.id.parse() == Ok(id)) {
            true => Ok(()),
            false => Err(self.missing(resource::tuning(&id.to_string()))),
        }
    }

    /// The one of `keys` that `value` names, by id or by name. Names are not unique, so a name
    /// that several keys share names the keys that haven't been revoked, or a revoked one when
    /// it has no other.
    pub fn pick_key(
        &self,
        keys: Vec<MetabolicClusterKeyResponse>,
        value: &str,
    ) -> anyhow::Result<MetabolicClusterKeyResponse> {
        match look_up(keys, value) {
            KeyLookup::One(key) => Ok(key),
            KeyLookup::Missing => Err(self.missing(resource::key(value))),
            KeyLookup::Several(keys) => {
                Err(shared_name(value, &keys, self.project(), self.context).into())
            }
        }
    }

    fn missing(&self, wanted: crate::console::Resource) -> anyhow::Error {
        wanted.missing_from(self.project(), self.context).into()
    }
}

/// Fail for a node that was revoked, which nothing can change.
fn refuse_revoked(node: &MetabolicNodeResponse) -> Result<(), CliError> {
    match node.status {
        NodeStatus::Revoked => Err(CliError::new(
            ErrorKind::Conflict,
            format!("Node '{}' was revoked.", node.name),
        )),
        _ => Ok(()),
    }
}

/// The error for a `project` that holds no cluster.
fn no_cluster(project: &Project, context: &CliContext) -> CliError {
    CliError::new(
        ErrorKind::NotFound,
        format!("{project} has no Metabolic cluster."),
    )
    .with_hint(format!(
        "Pass --project with a Metabolic project. {} Or create one with `{}`.",
        list_projects_hint(context),
        context.console_command::<CreateProject>(&["NAMESPACE/NAME", "--type", "metabolic"])
    ))
}

enum KeyLookup {
    One(MetabolicClusterKeyResponse),
    Missing,
    Several(Vec<MetabolicClusterKeyResponse>),
}

fn look_up(keys: Vec<MetabolicClusterKeyResponse>, value: &str) -> KeyLookup {
    let (by_id, by_name): (Vec<_>, Vec<_>) = keys
        .into_iter()
        .filter(|key| key.id == value || key.name == value)
        .partition(|key| key.id == value);
    if let Some(key) = by_id.into_iter().next() {
        return KeyLookup::One(key);
    }
    let (mut live, revoked): (Vec<_>, Vec<_>) = by_name
        .into_iter()
        .partition(|key| key.revoked_at.is_none());
    match live.len() {
        0 => revoked
            .into_iter()
            .next()
            .map_or(KeyLookup::Missing, KeyLookup::One),
        1 => KeyLookup::One(live.remove(0)),
        _ => KeyLookup::Several(live),
    }
}

/// The error for a name that several keys that haven't been revoked share, with their ids.
fn shared_name(
    value: &str,
    keys: &[MetabolicClusterKeyResponse],
    project: &Project,
    context: &CliContext,
) -> CliError {
    let created: Vec<String> = keys
        .iter()
        .map(|key| format!("{} (created {})", key.id, when(&key.created_at)))
        .collect();
    let list = context.command::<ListKeys>(&[]);
    CliError::new(
        ErrorKind::Conflict,
        format!("Several keys of {project} are named '{value}'."),
    )
    .with_hint(format!(
        "Revoke one by its id: {}. `{list}` shows them all.",
        created.join(", ")
    ))
}

/// The one of `nodes` whose id is `value`, else the one named `value`. A name is free once
/// its node is revoked, so a node that wasn't comes before one that was.
pub fn find_node(nodes: Vec<MetabolicNodeResponse>, value: &str) -> Option<MetabolicNodeResponse> {
    let (revoked, kept): (Vec<_>, Vec<_>) = nodes
        .into_iter()
        .partition(|node| node.status == NodeStatus::Revoked);
    let find =
        |nodes: Vec<MetabolicNodeResponse>| pick(nodes, value, |node| &node.id, |node| &node.name);
    find(kept).or_else(|| find(revoked))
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
    use crate::commands::metabolic::sample;
    use crate::error::{ErrorReport, classify};
    use crate::test_support::context;
    use crate::workspace::ProjectSource;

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

    #[rstest]
    #[case::revoked(NodeStatus::Revoked, false)]
    #[case::online(NodeStatus::Online, true)]
    #[case::offline(NodeStatus::Offline, true)]
    #[case::not_connected_yet(NodeStatus::Enrolled, true)]
    fn given_a_node_when_asking_whether_it_can_change_then_only_a_revoked_one_cannot(
        #[case] status: NodeStatus,
        #[case] allowed: bool,
    ) {
        let node = sample::node("gpu-1", status);

        let checked = refuse_revoked(&node);

        assert_eq!(checked.is_ok(), allowed);
    }

    #[rstest]
    #[case::by_name_a_node_that_was_revoked_before("gpu-1", "n-2")]
    #[case::by_id_a_node_that_was_revoked("n-1", "n-1")]
    #[case::by_name_a_node_that_was_only_revoked("gpu-3", "n-3")]
    fn given_a_name_that_a_revoked_node_held_when_finding_a_node_then_the_one_that_was_not_revoked_comes_first(
        #[case] value: &str,
        #[case] expected: &str,
    ) {
        let named = |id: &str, name: &str, status| {
            let mut node = sample::node(name, status);
            node.id = id.into();
            node
        };
        let nodes = vec![
            named("n-1", "gpu-1", NodeStatus::Revoked),
            named("n-2", "gpu-1", NodeStatus::Online),
            named("n-3", "gpu-3", NodeStatus::Revoked),
        ];

        let found = find_node(nodes, value);

        assert_eq!(found.map(|node| node.id).as_deref(), Some(expected));
    }

    fn key(id: &str, name: &str, revoked: bool) -> MetabolicClusterKeyResponse {
        let mut key = sample::key(name);
        key.id = id.into();
        key.revoked_at = revoked.then(|| "2026-12-10T09:00:00Z".into());
        key
    }

    fn ids(lookup: KeyLookup) -> Vec<String> {
        match lookup {
            KeyLookup::One(key) => vec![key.id],
            KeyLookup::Missing => Vec::new(),
            KeyLookup::Several(keys) => keys.into_iter().map(|key| key.id).collect(),
        }
    }

    #[rstest]
    #[case::by_id("k-2", &["k-2"])]
    #[case::by_name("support-bot", &["k-1"])]
    #[case::an_id_before_a_name("k-1", &["k-1"])]
    #[case::a_revoked_key_by_id("k-3", &["k-3"])]
    #[case::neither("billing-bot", &[])]
    fn given_keys_when_looking_one_up_by_a_value_then_its_id_matches_before_its_name(
        #[case] value: &str,
        #[case] expected: &[&str],
    ) {
        let keys = vec![
            key("k-1", "support-bot", false),
            key("k-2", "k-1", false),
            key("k-3", "old-bot", true),
        ];

        let lookup = look_up(keys, value);

        assert_eq!(ids(lookup), expected);
    }

    #[rstest]
    #[case::a_live_key_over_a_revoked_one(&[("k-1", true), ("k-2", false)], &["k-2"])]
    #[case::only_revoked_keys(&[("k-1", true), ("k-2", true)], &["k-1"])]
    #[case::several_live_keys(&[("k-1", false), ("k-2", true), ("k-3", false)], &["k-1", "k-3"])]
    fn given_keys_sharing_a_name_when_looking_one_up_by_it_then_the_live_ones_are_preferred(
        #[case] keys: &[(&str, bool)],
        #[case] expected: &[&str],
    ) {
        let keys = keys
            .iter()
            .map(|(id, revoked)| key(id, "support-bot", *revoked))
            .collect();

        let lookup = look_up(keys, "support-bot");

        assert_eq!(ids(lookup), expected);
    }

    #[test]
    fn given_live_keys_sharing_a_name_when_saying_so_then_it_is_a_conflict_whose_hint_names_each_id()
     {
        let keys = vec![
            key("k-1", "support-bot", false),
            key("k-2", "support-bot", false),
        ];
        let project = Project {
            namespace: "acme".into(),
            name: "chat".into(),
            source: ProjectSource::Flag,
        };
        let context = context(&["--project", "acme/chat"]);

        let error = shared_name("support-bot", &keys, &project, &context);

        let error = anyhow::Error::new(error);
        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::Conflict);
        let hint = report.hint.unwrap();
        assert!(hint.contains("k-1") && hint.contains("k-2"), "{hint}");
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
        let hint = report.hint.unwrap();
        assert!(hint.contains("`tracel projects list`"), "{hint}");
        assert!(
            hint.contains("`tracel projects create NAMESPACE/NAME --type metabolic`"),
            "{hint}"
        );
    }
}
