use std::io::{self, Write};

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;
use tracel_client::console::metabolic::{
    InstanceLoadResponse, InstancePhase, MetabolicNodeResponse, MetabolicProgramResponse,
    NodeStatus,
};

use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::commands::metabolic::placement::{NodeNames, Placed};
use crate::commands::metabolic::wording::{load_text, model_text, phase_name, yes_no};
use crate::context::CliContext;
use crate::ui::{Details, Human, Render, Table, counted, when};

/// Show a program, its settings and where it is placed
#[derive(Args, Debug)]
pub struct GetProgram {
    /// Program name or id
    #[arg(value_parser = NonEmptyStringValueParser::new())]
    pub program: String,
}

/// A program and its instances on the cluster's nodes.
#[derive(Serialize)]
pub struct ProgramDetails {
    pub program: MetabolicProgramResponse,
    pub instances: Vec<ProgramInstance>,
}

/// Where an instance of the program is placed, and how it does there.
#[derive(Serialize)]
pub struct ProgramInstance {
    pub node: String,
    pub node_status: NodeStatus,
    /// Whether it answers requests now: ready, on a node that is online.
    pub serving: bool,
    pub cards: Vec<String>,
    pub phase: Option<InstancePhase>,
    pub fault_code: Option<String>,
    pub fault_message: Option<String>,
    pub stalled_since: Option<String>,
    pub last_load: Option<InstanceLoadResponse>,
}

impl Command for GetProgram {
    const NAME: &'static str = "get";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = "The `program` and its `instances`, each with its `node`, `node_status`, `serving`, `cards`, `phase`, `fault_code`, `fault_message`, `stalled_since` and `last_load`.";
    type Scope = Project;
    type Output = ProgramDetails;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<ProgramDetails> {
        let cluster = ProjectCluster::find(project, context)?;
        let program = cluster.pick_program(cluster.programs()?, &self.program)?;
        let nodes = cluster.nodes()?;
        Ok(ProgramDetails {
            instances: instances_of(&program, &nodes),
            program,
        })
    }
}

/// The instances of `program` on `nodes`, node by node.
fn instances_of(
    program: &MetabolicProgramResponse,
    nodes: &[MetabolicNodeResponse],
) -> Vec<ProgramInstance> {
    let names = NodeNames::of(nodes);
    Placed::all(nodes)
        .filter(|placed| placed.instance.program_id == program.id)
        .map(|placed| {
            let instance = placed.instance.clone();
            ProgramInstance {
                node: placed.node.name.clone(),
                node_status: placed.node.status.clone(),
                serving: placed.serves(),
                cards: names.cards(placed.group),
                phase: instance.phase,
                fault_code: instance.fault_code,
                fault_message: instance.fault_message,
                stalled_since: instance.stalled_since,
                last_load: instance.last_load,
            }
        })
        .collect()
}

impl Render for ProgramDetails {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        let program = &self.program;
        Details::new()
            .field("Name", &program.name)
            .field("ID", &program.id)
            .field("Model", model_text(program))
            .field("In use", yes_no(program.in_use))
            .section("Settings", &program.settings)
            .write(out)?;

        writeln!(out)?;
        out.heading("Instances")?;
        Table::new(["NODE", "STATUS", "PHASE", "CARDS", "LAST LOAD", "PROBLEM"])
            .shrink("PROBLEM")
            .empty("Not placed on a node.")
            .rows(self.instances.iter().map(|instance| {
                [
                    instance.node.clone(),
                    instance.node_status.to_string(),
                    phase_name(instance.phase.as_ref()),
                    instance.cards.join(", "),
                    load_text(instance.last_load.as_ref()),
                    problem_text(instance),
                ]
            }))
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        let name = &self.program.name;
        let placed = self.instances.len() as u64;
        let serving = self
            .instances
            .iter()
            .filter(|instance| instance.serving)
            .count() as u64;
        Some(match self.instances.as_slice() {
            [] => format!("{name} is not placed on a node."),
            [only] if only.serving => format!("{name} is ready on {}.", only.node),
            [only] => format!("{name} is not serving on {}.", only.node),
            _ if serving == placed => {
                format!("{name} is ready on {}.", counted(placed, ["node", "nodes"]))
            }
            _ => format!("{name} is ready on {serving} of {placed} nodes."),
        })
    }
}

/// What went wrong with an instance: its fault, or since when it has loaded nothing.
fn problem_text(instance: &ProgramInstance) -> String {
    match (
        &instance.fault_message,
        &instance.fault_code,
        &instance.stalled_since,
    ) {
        (Some(message), _, _) => message.clone(),
        (None, Some(code), _) => code.clone(),
        (None, None, Some(since)) => format!("stalled since {}", when(since)),
        (None, None, None) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::metabolic::{ComputeGroupResponse, GroupDeviceResponse};

    use super::*;
    use crate::commands::metabolic::sample::{instance, node, program, serving};

    fn placed_on(node: &str, status: NodeStatus, serving: bool) -> ProgramInstance {
        ProgramInstance {
            node: node.into(),
            node_status: status,
            serving,
            cards: Vec::new(),
            phase: Some(InstancePhase::Ready),
            fault_code: None,
            fault_message: None,
            stalled_since: None,
            last_load: None,
        }
    }

    fn details(instances: Vec<ProgramInstance>) -> ProgramDetails {
        ProgramDetails {
            program: program("support"),
            instances,
        }
    }

    #[test]
    fn given_a_program_on_two_nodes_when_joining_it_with_its_instances_then_only_its_own_are_kept_in_node_order()
     {
        let nodes = [
            serving(
                node("gpu-1", NodeStatus::Online),
                [
                    instance("support", InstancePhase::Ready),
                    instance("triage", InstancePhase::Ready),
                ],
            ),
            serving(
                node("gpu-2", NodeStatus::Online),
                [instance("triage", InstancePhase::Ready)],
            ),
            serving(
                node("gpu-3", NodeStatus::Online),
                [instance("support", InstancePhase::Ready)],
            ),
        ];

        let instances = instances_of(&program("support"), &nodes);

        let on: Vec<&str> = instances
            .iter()
            .map(|instance| instance.node.as_str())
            .collect();
        assert_eq!(on, ["gpu-1", "gpu-3"]);
    }

    #[test]
    fn given_an_instance_on_a_node_with_a_card_lent_by_another_when_joining_it_then_the_card_names_its_lender()
     {
        let lending = ComputeGroupResponse {
            devices: vec![
                GroupDeviceResponse::Own("cuda:0".into()),
                GroupDeviceResponse::Lent {
                    node_id: "id-of-gpu-2".into(),
                    label: "cuda:0".into(),
                },
            ],
            instances: vec![instance("support", InstancePhase::Ready)],
        };
        let mut borrower = node("gpu-1", NodeStatus::Online);
        borrower.groups.push(lending);
        let nodes = [borrower, node("gpu-2", NodeStatus::Online)];

        let instances = instances_of(&program("support"), &nodes);

        assert_eq!(instances[0].cards, ["cuda:0", "cuda:0 of gpu-2"]);
    }

    #[rstest]
    #[case::ready_on_an_online_node(NodeStatus::Online, true)]
    #[case::ready_on_an_offline_node(NodeStatus::Offline, false)]
    fn given_a_ready_instance_when_joining_it_then_it_serves_only_on_an_online_node(
        #[case] status: NodeStatus,
        #[case] expected: bool,
    ) {
        let nodes = [serving(
            node("gpu-1", status.clone()),
            [instance("support", InstancePhase::Ready)],
        )];

        let instances = instances_of(&program("support"), &nodes);

        assert_eq!(
            (instances[0].node_status.clone(), instances[0].serving),
            (status, expected)
        );
    }

    #[rstest]
    #[case::not_placed(vec![], "support is not placed on a node.")]
    #[case::serving_on_one_node(
        vec![placed_on("gpu-1", NodeStatus::Online, true)],
        "support is ready on gpu-1."
    )]
    #[case::ready_on_an_offline_node(
        vec![placed_on("gpu-1", NodeStatus::Offline, false)],
        "support is not serving on gpu-1."
    )]
    #[case::serving_on_every_node(
        vec![placed_on("gpu-1", NodeStatus::Online, true), placed_on("gpu-2", NodeStatus::Online, true)],
        "support is ready on 2 nodes."
    )]
    #[case::serving_on_some_nodes(
        vec![placed_on("gpu-1", NodeStatus::Online, true), placed_on("gpu-2", NodeStatus::Offline, false)],
        "support is ready on 1 of 2 nodes."
    )]
    fn given_the_instances_of_a_program_when_summarising_it_then_it_counts_those_that_serve(
        #[case] instances: Vec<ProgramInstance>,
        #[case] expected: &str,
    ) {
        let summary = details(instances).summary();

        assert_eq!(summary.as_deref(), Some(expected));
    }

    #[rstest]
    #[case::a_message(Some("Out of memory"), Some("oom"), Some("2026"), "Out of memory")]
    #[case::only_a_code(None, Some("oom"), Some("2026"), "oom")]
    #[case::only_a_stall(None, None, Some("recently"), "stalled since recently")]
    #[case::nothing(None, None, None, "")]
    fn given_an_instance_when_saying_what_went_wrong_then_a_fault_comes_before_a_stall(
        #[case] message: Option<&str>,
        #[case] code: Option<&str>,
        #[case] stalled_since: Option<&str>,
        #[case] expected: &str,
    ) {
        let mut placed = placed_on("gpu-1", NodeStatus::Online, true);
        placed.fault_message = message.map(String::from);
        placed.fault_code = code.map(String::from);
        placed.stalled_since = stalled_since.map(String::from);

        let problem = problem_text(&placed);

        assert_eq!(problem, expected);
    }
}
