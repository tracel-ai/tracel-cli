use std::thread;
use std::time::Duration;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;
use tracel_client::console::metabolic::{MetabolicNodeResponse, NodeStatus};

use crate::command::{Command, Confirmation, Effect, Project, Question};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::commands::metabolic::placement::Placed;
use crate::commands::metabolic::wording::stops_text;
use crate::context::CliContext;
use crate::error::{CliError, classify};
use crate::ui::{FlowResult, Layout, duration};

const REVOKE_VERB: &str = "revoke it";
const WARNING: &str = "It can never reconnect.";
const DEFAULT_GRACE_SECONDS: u64 = 30;

/// Revoke a node, so that it can never reconnect
///
/// Revoking cuts the replies in progress at once. So the programs that run on the node, or on a
/// card it lends, are unloaded first, and their replies get `--grace` seconds (30 by default)
/// to finish. `--now` skips both, and so does a node that isn't connected, which has no replies
/// in progress. Another node is unloaded first only when everything it runs is on the revoked
/// node's cards alone. Otherwise it keeps its programs, and the question says which of them use
/// those cards and will have their replies cut.
///
/// A `revoke` that stops after unloading leaves the node enrolled with nothing on it, and says
/// which programs were unloaded. Running it again revokes at once.
#[derive(Args, Debug)]
#[command(mut_arg("yes", |yes| yes.help("Revoke without asking")))]
pub struct RevokeNode {
    /// Node name or id
    #[arg(value_name = "NODE", value_parser = NonEmptyStringValueParser::new())]
    pub node: String,
    /// Seconds to let replies in progress finish, once the programs are unloaded
    #[arg(
        long,
        value_name = "SECONDS",
        default_value_t = DEFAULT_GRACE_SECONDS,
        conflicts_with = "now"
    )]
    pub grace: u64,
    /// Revoke at once, without unloading the programs or waiting for replies
    #[arg(long)]
    pub now: bool,
    #[command(flatten)]
    pub confirmation: Confirmation,
}

#[derive(Serialize)]
pub struct NodeRevoked {
    pub id: String,
    pub name: String,
    pub revoked: bool,
    /// The programs that were unloaded first.
    pub unloaded: Vec<String>,
    /// How long replies in progress were given to finish.
    pub grace_seconds: u64,
}

impl Command for RevokeNode {
    const NAME: &'static str = "revoke";
    const EFFECT: Effect = Effect::Destroy;
    const RETURNS: &'static str = "The node's `id` and `name`, whether it is `revoked`, the programs `unloaded` first and the `grace_seconds` their replies were given.";
    type Scope = Project;
    type Output = FlowResult<NodeRevoked>;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Revoke node '{}'", self.node))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let cluster = ProjectCluster::find(project, context)?;
        let nodes = cluster.nodes()?;
        let node = cluster.pick_changeable(nodes.clone(), &self.node)?;
        let first = wind_down(&node, &nodes, self.now, self.grace);
        self.ask(&node, &nodes, &first, context)?;
        let mut unloaded = Vec::new();
        unload(&cluster, &node, &first, &mut unloaded, context)
            .and_then(|()| cluster.revoke_node(&node))
            .map_err(|error| explain_half_done(error, &unloaded, &node.name, context))?;
        let summary = format!("Revoked {}.", node.name);
        let revoked = NodeRevoked {
            id: node.id.clone(),
            name: node.name.clone(),
            revoked: true,
            unloaded: first.programs(),
            grace_seconds: first.grace.as_secs(),
        };
        Ok(FlowResult::new(revoked, summary))
    }
}

impl RevokeNode {
    /// Ask whether to revoke `node`, naming what stops serving with it and the replies that
    /// `first` can't spare.
    fn ask(
        &self,
        node: &MetabolicNodeResponse,
        nodes: &[MetabolicNodeResponse],
        first: &WindDown<'_>,
        context: &CliContext,
    ) -> anyhow::Result<()> {
        let name = &node.name;
        let question = Question {
            text: format!("Revoke {name}?"),
            action: format!("Revoking {name}"),
            verb: REVOKE_VERB,
            declined: format!("{name} was not revoked."),
        };
        let told: Vec<String> = stops_text(name, &Placed::stopping_with(node, nodes))
            .into_iter()
            .chain(
                first
                    .cut
                    .iter()
                    .map(|(holder, programs)| cut_text(holder, programs, name)),
            )
            .collect();
        let told = (!told.is_empty()).then(|| told.join(" "));
        self.confirmation
            .clone()
            .ask_naming(context.terminal(), question, WARNING, told.as_deref())
    }
}

/// What is done to a cluster before a node is revoked.
struct WindDown<'a> {
    /// The nodes to take every program off, since nothing they run is left without the node.
    pub unload: Vec<&'a MetabolicNodeResponse>,
    /// The programs that use the node's cards from a node that keeps some of what it runs, so
    /// that it is not unloaded first: each such node's name with them.
    pub cut: Vec<(String, Vec<String>)>,
    /// How long replies in progress are given to finish, once the programs are unloaded.
    pub grace: Duration,
}

impl WindDown<'_> {
    /// The programs that unloading takes off, each once.
    pub fn programs(&self) -> Vec<String> {
        Placed::programs(
            self.unload
                .iter()
                .copied()
                .flat_map(Placed::on)
                .map(|placed| placed.instance),
        )
    }
}

/// What to do before revoking `node`: unload what would be gone with it, and give replies
/// in progress `grace` seconds. `now` skips that, and so does a node that is not connected,
/// which has no replies in progress.
fn wind_down<'a>(
    node: &MetabolicNodeResponse,
    nodes: &'a [MetabolicNodeResponse],
    now: bool,
    grace: u64,
) -> WindDown<'a> {
    let connected = |node: &MetabolicNodeResponse| {
        matches!(node.status, NodeStatus::Online | NodeStatus::Draining)
    };
    let replying: Vec<&'a MetabolicNodeResponse> = nodes
        .iter()
        .filter(|holder| !now && connected(node) && connected(holder))
        .collect();
    let goes_whole = |holder: &MetabolicNodeResponse| {
        Placed::on(holder).all(|placed| placed.goes_with(&node.id))
    };
    let unload: Vec<&'a MetabolicNodeResponse> = replying
        .iter()
        .copied()
        .filter(|holder| Placed::on(holder).next().is_some() && goes_whole(holder))
        .collect();
    let cut = replying
        .iter()
        .copied()
        .filter(|holder| !goes_whole(holder))
        .map(|holder| {
            let using = Placed::on(holder)
                .filter(|placed| placed.uses(&node.id))
                .map(|placed| placed.instance);
            (holder.name.clone(), Placed::programs(using))
        })
        .filter(|(_, programs)| !programs.is_empty())
        .collect();
    let grace = Duration::from_secs(if unload.is_empty() { 0 } else { grace });
    WindDown { unload, cut, grace }
}

/// That the replies of `programs` on `holder`, which use the cards of `lender`, are cut.
fn cut_text(holder: &str, programs: &[String], lender: &str) -> String {
    let (uses, its) = match programs.len() {
        1 => ("uses", "its"),
        _ => ("use", "their"),
    };
    format!(
        "{} on {holder} {uses} {lender}'s cards, so {its} replies in progress will be cut.",
        programs.join(" and ")
    )
}

/// Unload what `first` says, adding each program to `unloaded`, and give replies in progress
/// the time it says before `node` is revoked.
fn unload(
    cluster: &ProjectCluster<'_>,
    node: &MetabolicNodeResponse,
    first: &WindDown<'_>,
    unloaded: &mut Vec<String>,
    context: &CliContext,
) -> anyhow::Result<()> {
    if first.unload.is_empty() {
        return Ok(());
    }
    let terminal = context.terminal();
    for holder in &first.unload {
        let programs = Placed::programs(Placed::on(holder).map(|placed| placed.instance));
        cluster.unload_node(holder)?;
        terminal.step(&format!(
            "Unloaded {} from {}.",
            programs.join(", "),
            holder.name
        ));
        unloaded.extend(programs);
    }
    terminal.info(&format!(
        "If you stop now, finish with `{}`, which revokes at once.",
        context.command::<RevokeNode>(&[&node.name])
    ));
    let given = duration(first.grace);
    let spinner = terminal.spinner(format!("Waiting {given} for replies to finish"));
    thread::sleep(first.grace);
    spinner.clear();
    terminal.step(&format!("Waited {given} for replies to finish."));
    Ok(())
}

/// Say how far the revocation of `node` got, when it failed after programs were `unloaded`.
fn explain_half_done(
    error: anyhow::Error,
    unloaded: &[String],
    node: &str,
    context: &CliContext,
) -> anyhow::Error {
    if unloaded.is_empty() {
        return error;
    }
    let again = context.command::<RevokeNode>(&[node]);
    CliError::new(
        classify(&error),
        format!(
            "Unloaded {}, but couldn't revoke {node}: {error:#}",
            unloaded.join(", ")
        ),
    )
    .with_hint(format!("{node} is still enrolled. Finish with `{again}`."))
    .into()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::metabolic::{GroupDeviceResponse, InstancePhase};

    use super::*;
    use crate::commands::metabolic::sample::{borrowing, instance, node, serving};
    use crate::error::{ErrorKind, ErrorReport};
    use crate::test_support::{arguments, context};

    fn holding(status: NodeStatus) -> MetabolicNodeResponse {
        serving(
            node("gpu-1", status),
            [
                instance("support", InstancePhase::Ready),
                instance("triage", InstancePhase::LoadingWeights),
            ],
        )
    }

    #[rstest]
    #[case::online(NodeStatus::Online, false, 30, &["support", "triage"], 30)]
    #[case::given_longer(NodeStatus::Online, false, 120, &["support", "triage"], 120)]
    #[case::draining(NodeStatus::Draining, false, 30, &["support", "triage"], 30)]
    #[case::online_revoked_at_once(NodeStatus::Online, true, 30, &[], 0)]
    #[case::offline(NodeStatus::Offline, false, 30, &[], 0)]
    #[case::not_connected_yet(NodeStatus::Enrolled, false, 30, &[], 0)]
    fn given_a_node_that_holds_programs_when_planning_its_revocation_then_only_a_connected_one_is_unloaded_and_not_with_now(
        #[case] status: NodeStatus,
        #[case] now: bool,
        #[case] grace: u64,
        #[case] unload: &[&str],
        #[case] grace_seconds: u64,
    ) {
        let nodes = [holding(status)];

        let first = wind_down(&nodes[0], &nodes, now, grace);

        assert_eq!(first.programs(), unload);
        assert_eq!(first.grace, Duration::from_secs(grace_seconds));
    }

    #[test]
    fn given_a_connected_node_that_holds_nothing_when_planning_its_revocation_then_no_replies_are_waited_for()
     {
        let nodes = [node("gpu-1", NodeStatus::Online)];

        let first = wind_down(&nodes[0], &nodes, false, 30);

        assert_eq!(first.grace, Duration::ZERO);
    }

    #[test]
    fn given_a_node_whose_only_programs_run_on_lent_cards_alone_when_revoking_the_lender_then_they_are_unloaded_from_it()
     {
        let mut borrower = borrowing(
            serving(
                node("gpu-1", NodeStatus::Online),
                [instance("support", InstancePhase::Ready)],
            ),
            "gpu-2",
        );
        borrower.groups[0]
            .devices
            .retain(|device| matches!(device, GroupDeviceResponse::Lent { .. }));
        let nodes = [borrower, node("gpu-2", NodeStatus::Online)];

        let first = wind_down(&nodes[1], &nodes, false, 30);

        assert_eq!(first.programs(), ["support"]);
        assert_eq!(first.unload[0].name, "gpu-1");
        assert!(first.cut.is_empty());
    }

    /// gpu-1 runs `support` on its own card and a card that gpu-2 lends, and `triage` on its
    /// own card only.
    fn partly_borrowing() -> [MetabolicNodeResponse; 2] {
        let lent = borrowing(
            serving(
                node("gpu-1", NodeStatus::Online),
                [instance("support", InstancePhase::Ready)],
            ),
            "gpu-2",
        );
        let borrower = serving(lent, [instance("triage", InstancePhase::Ready)]);
        [borrower, node("gpu-2", NodeStatus::Online)]
    }

    #[test]
    fn given_a_program_that_also_runs_on_its_own_nodes_card_when_revoking_the_lender_then_it_is_not_unloaded()
     {
        let borrower = borrowing(
            serving(
                node("gpu-1", NodeStatus::Online),
                [instance("support", InstancePhase::Ready)],
            ),
            "gpu-2",
        );
        let nodes = [borrower, node("gpu-2", NodeStatus::Online)];

        let first = wind_down(&nodes[1], &nodes, false, 30);

        assert!(first.unload.is_empty());
        assert_eq!(
            first.cut,
            [("gpu-1".to_string(), vec!["support".to_string()])]
        );
    }

    #[test]
    fn given_a_node_that_holds_other_programs_when_revoking_its_lender_then_nothing_is_unloaded_and_the_cut_one_is_named()
     {
        let nodes = partly_borrowing();

        let first = wind_down(&nodes[1], &nodes, false, 30);

        assert!(first.unload.is_empty());
        assert_eq!(
            first.cut,
            [("gpu-1".to_string(), vec!["support".to_string()])]
        );
    }

    fn revoked_with_no_one_to_answer(nodes: &[MetabolicNodeResponse], revoked: usize) -> String {
        let revoke: RevokeNode = arguments(&["gpu"]);
        let first = wind_down(&nodes[revoked], nodes, false, 30);

        let error = revoke
            .ask(&nodes[revoked], nodes, &first, &context(&[]))
            .unwrap_err();

        ErrorReport::new(&error).message.to_string()
    }

    #[test]
    fn given_a_node_that_stops_nothing_when_asking_to_revoke_it_then_the_error_carries_the_warning()
    {
        let nodes = [node("gpu-1", NodeStatus::Online)];

        let message = revoked_with_no_one_to_answer(&nodes, 0);

        assert_eq!(
            message,
            "Revoking gpu-1 needs confirmation. It can never reconnect."
        );
    }

    #[test]
    fn given_replies_that_cannot_be_spared_when_asking_to_revoke_then_the_error_names_them() {
        let nodes = partly_borrowing();

        let message = revoked_with_no_one_to_answer(&nodes, 1);

        assert!(
            message.ends_with(
                "support on gpu-1 uses gpu-2's cards, so its replies in progress will be cut."
            ),
            "{message}"
        );
    }

    fn unreachable() -> anyhow::Error {
        tracel_client::ClientError::InternalServerError.into()
    }

    #[test]
    fn given_programs_already_unloaded_when_the_revocation_fails_then_it_says_how_to_finish() {
        let unloaded = ["support".to_string()];

        let error = explain_half_done(unreachable(), &unloaded, "gpu-1", &context(&[]));

        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::Unavailable);
        assert!(
            report
                .message
                .starts_with("Unloaded support, but couldn't revoke gpu-1: "),
            "{}",
            report.message
        );
        assert!(
            report
                .hint
                .unwrap()
                .contains("tracel metabolic nodes revoke gpu-1")
        );
    }

    #[test]
    fn given_nothing_unloaded_when_the_revocation_fails_then_the_error_stays_as_it_is() {
        let error = explain_half_done(unreachable(), &[], "gpu-1", &context(&[]));

        assert!(error.downcast_ref::<tracel_client::ClientError>().is_some());
    }
}
