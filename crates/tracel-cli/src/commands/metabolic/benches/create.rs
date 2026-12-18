use std::time::Duration;

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use tracel_client::console::metabolic::{
    InstancePhase, MetabolicNodeBenchResponse, MetabolicNodeResponse, NodeStatus,
};

use super::wait::WaitForBench;
use super::waiting::Waiter;
use super::wording::reported_text;
use crate::command::{Command, Confirmation, Effect, Project, Question};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::commands::metabolic::impact::Impact;
use crate::commands::metabolic::nodes::{GetNode, WaitForNode};
use crate::commands::metabolic::placement::Placed;
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::{FlowResult, Layout};

const BENCH_VERB: &str = "run it";
const DISRUPTION: &str = "It stops taking requests, waits for replies in progress to finish, \
                          then measures its programs until the bench ends.";

/// Order a bench of a node
///
/// The node measures the programs it serves, which takes a few minutes. It stops taking requests
/// until the bench ends, so the command asks first when the node serves anything. A node that is
/// neither online nor draining, that is measuring already, or that has no program ready to
/// measure fails with `CONFLICT` before anything is asked.
///
/// With `--wait`, it waits until the node's report has arrived, and fails with `FAILED` when the
/// node refuses the bench or the bench is lost, as `metabolic benches wait` does.
#[derive(Args, Debug)]
#[command(mut_arg("yes", |yes| yes.help("Order the bench without asking")))]
pub struct CreateBench {
    /// Node name or id
    #[arg(value_name = "NODE", value_parser = NonEmptyStringValueParser::new())]
    pub node: String,
    /// Wait until the node has reported the bench
    #[arg(long)]
    pub wait: bool,
    /// With --wait, stop waiting after this many seconds
    #[arg(
        long,
        value_name = "SECONDS",
        requires = "wait",
        value_parser = clap::value_parser!(u64).range(1..)
    )]
    pub timeout: Option<u64>,
    /// With --wait, check the bench every this many seconds
    #[arg(
        long,
        value_name = "SECONDS",
        default_value_t = 5,
        requires = "wait",
        value_parser = clap::value_parser!(u64).range(1..)
    )]
    pub interval: u64,
    #[command(flatten)]
    pub confirmation: Confirmation,
}

impl Command for CreateBench {
    const NAME: &'static str = "create";
    const EFFECT: Effect = Effect::Disrupt;
    const RETURNS: &'static str = "The bench that was ordered, with its `id`, `node_id`, `node_name`, `phase` and the time it was `requested_at`. With `--wait` it is the bench once its report has arrived, and `metabolic benches get` shows the report.";
    type Scope = Project;
    type Output = FlowResult<MetabolicNodeBenchResponse>;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Bench node '{}'", self.node))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let cluster = ProjectCluster::find(project, context)?;
        let nodes = cluster.nodes()?;
        let node = cluster.pick_changeable(nodes.clone(), &self.node)?;
        if let Some(refusal) = Refusal::of(&node) {
            return Err(refusal.into_error(&node.name, context).into());
        }
        self.ask(&node, &nodes, context)?;
        let ordered = cluster.start_bench(&node)?;
        if !self.wait {
            let wait = context.command::<WaitForBench>(&[&ordered.id]);
            let summary = format!("Ordered a bench of {}.", node.name);
            return Ok(FlowResult::new(ordered, summary).followed_by([wait]));
        }
        let waiter = Waiter::new(
            &cluster,
            Duration::from_secs(self.interval),
            self.timeout.map(Duration::from_secs),
        );
        let reported = waiter.wait(&ordered.id, context)?;
        let summary = reported_text(&reported.bench);
        Ok(FlowResult::new(reported.bench, summary))
    }
}

impl CreateBench {
    /// Ask whether to bench `node`, when that interrupts what it serves.
    fn ask(
        &self,
        node: &MetabolicNodeResponse,
        nodes: &[MetabolicNodeResponse],
        context: &CliContext,
    ) -> anyhow::Result<()> {
        let name = &node.name;
        let impact = Impact::of(node, nodes);
        if !impact.disrupts() {
            return Ok(());
        }
        let question = Question {
            text: format!("Run a bench of {name}?"),
            action: format!("Running a bench of {name}"),
            verb: BENCH_VERB,
            declined: format!("No bench of {name} was run."),
        };
        self.confirmation.clone().ask_naming(
            context.terminal(),
            question,
            DISRUPTION,
            impact.stops(),
        )
    }
}

/// Why a bench of a node can't be run.
#[derive(Debug, PartialEq, Eq)]
enum Refusal {
    /// The node is not connected to the Tracel Console.
    NotConnected(NodeStatus),
    /// It is measuring already.
    AlreadyBenching,
    /// None of its programs is ready to measure.
    NothingToMeasure,
}

impl Refusal {
    /// Why `node` can't be benched, when it can't.
    fn of(node: &MetabolicNodeResponse) -> Option<Self> {
        let phases: Vec<Option<&InstancePhase>> = Placed::on(node)
            .map(|placed| placed.instance.phase.as_ref())
            .collect();
        let benching = phases.contains(&Some(&InstancePhase::Benching));
        let ready = phases.contains(&Some(&InstancePhase::Ready));
        match (&node.status, benching, ready) {
            (NodeStatus::Online | NodeStatus::Draining, true, _) => Some(Self::AlreadyBenching),
            (NodeStatus::Online | NodeStatus::Draining, false, false) => {
                Some(Self::NothingToMeasure)
            }
            (NodeStatus::Online | NodeStatus::Draining, false, true) => None,
            (status, ..) => Some(Self::NotConnected(status.clone())),
        }
    }

    fn into_error(self, node: &str, context: &CliContext) -> CliError {
        match self {
            Self::NotConnected(status) => CliError::new(
                ErrorKind::Conflict,
                format!("{node} is {status}, and a bench needs it online."),
            )
            .with_hint(format!(
                "Wait for it with `{}`.",
                context.command::<WaitForNode>(&[node])
            )),
            Self::AlreadyBenching => CliError::new(
                ErrorKind::Conflict,
                format!("{node} is running a bench already."),
            ),
            Self::NothingToMeasure => CliError::new(
                ErrorKind::Conflict,
                format!("{node} has no program ready to measure."),
            )
            .with_hint(format!(
                "Check what it serves with `{}`.",
                context.command::<GetNode>(&[node])
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::commands::metabolic::sample::{borrowing, instance, node, serving, serving_support};
    use crate::error::{ErrorReport, classify};
    use crate::test_support::{arguments, context};

    fn serving_in(status: NodeStatus, phases: &[InstancePhase]) -> MetabolicNodeResponse {
        let instances = phases
            .iter()
            .cloned()
            .map(|phase| instance("support", phase));
        serving(node("gpu-1", status), instances)
    }

    #[rstest]
    #[case::online_with_a_program_ready(NodeStatus::Online, &[InstancePhase::Ready], None)]
    #[case::draining_with_a_program_ready(NodeStatus::Draining, &[InstancePhase::Ready], None)]
    #[case::one_ready_among_others(
        NodeStatus::Online,
        &[InstancePhase::LoadingWeights, InstancePhase::Ready],
        None
    )]
    #[case::offline(
        NodeStatus::Offline,
        &[InstancePhase::Ready],
        Some(Refusal::NotConnected(NodeStatus::Offline))
    )]
    #[case::not_connected_yet(
        NodeStatus::Enrolled,
        &[],
        Some(Refusal::NotConnected(NodeStatus::Enrolled))
    )]
    #[case::measuring_already(
        NodeStatus::Online,
        &[InstancePhase::Benching, InstancePhase::Ready],
        Some(Refusal::AlreadyBenching)
    )]
    #[case::serving_nothing(NodeStatus::Online, &[], Some(Refusal::NothingToMeasure))]
    #[case::still_loading(
        NodeStatus::Online,
        &[InstancePhase::LoadingWeights],
        Some(Refusal::NothingToMeasure)
    )]
    fn given_a_node_when_asking_whether_it_can_be_benched_then_only_a_connected_node_with_a_program_ready_and_no_bench_can(
        #[case] status: NodeStatus,
        #[case] phases: &[InstancePhase],
        #[case] expected: Option<Refusal>,
    ) {
        let refusal = Refusal::of(&serving_in(status, phases));

        assert_eq!(refusal, expected);
    }

    #[rstest]
    #[case::not_connected(
        Refusal::NotConnected(NodeStatus::Offline),
        "is offline",
        "tracel metabolic nodes wait gpu-1"
    )]
    #[case::nothing_to_measure(
        Refusal::NothingToMeasure,
        "no program ready",
        "tracel metabolic nodes get gpu-1"
    )]
    fn given_a_refusal_when_saying_it_then_it_conflicts_and_the_hint_names_the_command_that_helps(
        #[case] refusal: Refusal,
        #[case] fact: &str,
        #[case] command: &str,
    ) {
        let context = context(&["--project", "acme/chat"]);

        let error = refusal.into_error("gpu-1", &context);

        let error = anyhow::Error::new(error);
        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::Conflict);
        assert!(report.message.contains(fact), "{}", report.message);
        assert!(report.hint.unwrap().contains(command));
    }

    #[test]
    fn given_a_node_already_measuring_when_saying_it_then_it_conflicts() {
        let error = Refusal::AlreadyBenching.into_error("gpu-1", &context(&[]));

        assert_eq!(error.kind, ErrorKind::Conflict);
        assert!(error.to_string().contains("gpu-1"), "{error}");
    }

    fn benching_gpu_1() -> CreateBench {
        arguments(&["gpu-1"])
    }

    #[test]
    fn given_a_node_that_serves_nothing_when_asking_to_bench_it_then_nothing_is_asked() {
        let nodes = [node("gpu-1", NodeStatus::Online)];

        let asked = benching_gpu_1().ask(&nodes[0], &nodes, &context(&[]));

        assert!(asked.is_ok());
    }

    #[test]
    fn given_a_node_that_is_draining_when_asking_to_bench_it_then_nothing_is_asked() {
        let nodes = [serving_support("gpu-1", NodeStatus::Draining)];

        let asked = benching_gpu_1().ask(&nodes[0], &nodes, &context(&[]));

        assert!(asked.is_ok());
    }

    #[rstest]
    #[case::served_elsewhere_too(&["gpu-1", "gpu-2"], false)]
    #[case::served_only_here(&["gpu-1"], true)]
    fn given_a_node_that_serves_when_asking_to_bench_it_with_no_one_to_answer_then_the_error_says_what_it_interrupts(
        #[case] serving_nodes: &[&str],
        #[case] names_what_stops: bool,
    ) {
        let nodes: Vec<MetabolicNodeResponse> = serving_nodes
            .iter()
            .map(|name| serving_support(name, NodeStatus::Online))
            .collect();

        let error = benching_gpu_1()
            .ask(&nodes[0], &nodes, &context(&[]))
            .unwrap_err();

        let message = ErrorReport::new(&error).message;
        assert!(message.contains("needs confirmation"), "{message}");
        assert!(message.contains(DISRUPTION), "{message}");
        assert_eq!(
            message.contains("support runs only on gpu-1"),
            names_what_stops
        );
    }

    #[test]
    fn given_a_node_lending_a_card_to_a_program_served_nowhere_else_when_asking_to_bench_it_then_the_error_names_the_program()
     {
        let nodes = [
            node("gpu-1", NodeStatus::Online),
            borrowing(serving_support("gpu-2", NodeStatus::Online), "gpu-1"),
        ];

        let error = benching_gpu_1()
            .ask(&nodes[0], &nodes, &context(&[]))
            .unwrap_err();

        let message = ErrorReport::new(&error).message;
        assert!(message.contains("support runs only on gpu-1"), "{message}");
    }
}
