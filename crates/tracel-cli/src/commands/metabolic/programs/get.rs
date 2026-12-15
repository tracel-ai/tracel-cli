use std::io::{self, Write};

use clap::Args;
use clap::builder::NonEmptyStringValueParser;
use serde::Serialize;
use tracel_client::console::metabolic::{
    InstanceLoadResponse, InstancePhase, MetabolicNodeResponse, MetabolicProgramResponse,
};

use super::model_text;
use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::{find_cluster, pick, program};
use crate::commands::metabolic::placement::{NodeNames, load_text, phase_name, placed};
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
    program: MetabolicProgramResponse,
    instances: Vec<ProgramInstance>,
}

/// Where an instance of the program is placed, and how it does there.
#[derive(Serialize)]
pub struct ProgramInstance {
    node: String,
    cards: Vec<String>,
    phase: Option<InstancePhase>,
    fault_code: Option<String>,
    fault_message: Option<String>,
    stalled_since: Option<String>,
    last_load: Option<InstanceLoadResponse>,
}

impl Command for GetProgram {
    const NAME: &'static str = "get";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = ProgramDetails;

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<ProgramDetails> {
        let console = project.connect(context)?;
        let cluster = find_cluster(&console, context)?;
        let programs = console.ask(|_, _| cluster.programs())?;
        let found = pick(
            programs,
            &self.program,
            |program| &program.id,
            |program| &program.name,
        )
        .ok_or_else(|| program(&self.program).missing_from(console.project(), context))?;
        let nodes = console.ask(|_, _| cluster.nodes())?;
        Ok(ProgramDetails {
            instances: instances_of(&found, &nodes),
            program: found,
        })
    }
}

/// The instances of `program` on `nodes`, node by node.
fn instances_of(
    program: &MetabolicProgramResponse,
    nodes: &[MetabolicNodeResponse],
) -> Vec<ProgramInstance> {
    let names = NodeNames::of(nodes);
    placed(nodes)
        .filter(|placed| placed.instance.program_id == program.id)
        .map(|placed| {
            let instance = placed.instance.clone();
            ProgramInstance {
                node: placed.node.name.clone(),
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
            .field("In use", if program.in_use { "yes" } else { "no" })
            .section("Settings", &program.settings)
            .write(out)?;

        writeln!(out)?;
        out.heading("Instances")?;
        Table::new(["NODE", "PHASE", "CARDS", "LAST LOAD", "PROBLEM"])
            .shrink("PROBLEM")
            .empty("Not placed on a node.")
            .rows(self.instances.iter().map(|instance| {
                [
                    instance.node.clone(),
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
        let ready = self
            .instances
            .iter()
            .filter(|instance| instance.phase == Some(InstancePhase::Ready))
            .count() as u64;
        Some(match self.instances.as_slice() {
            [] => format!("{name} is not placed on a node."),
            [only] => match &only.phase {
                Some(phase) => format!("{name} is {} on {}.", phase_name(Some(phase)), only.node),
                None => format!("{name} is placed on {}.", only.node),
            },
            _ if ready == placed => {
                format!("{name} is ready on {}.", counted(placed, ["node", "nodes"]))
            }
            _ => format!("{name} is ready on {ready} of {placed} nodes."),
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
        (None, None, None) => "-".into(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Map;
    use tracel_client::console::metabolic::{
        ComputeGroupResponse, GroupDeviceResponse, NodeStatus, NodeUpgradeResponse,
        ProgramInstanceResponse,
    };

    use super::*;

    fn program(id: &str) -> MetabolicProgramResponse {
        MetabolicProgramResponse {
            id: id.into(),
            name: id.into(),
            model_version: None,
            model_version_id: "version".into(),
            settings: Map::new(),
            in_use: true,
        }
    }

    fn group(devices: Vec<GroupDeviceResponse>, programs: &[&str]) -> ComputeGroupResponse {
        ComputeGroupResponse {
            devices,
            instances: programs
                .iter()
                .map(|program| ProgramInstanceResponse {
                    program_id: (*program).into(),
                    name: (*program).into(),
                    phase: Some(InstancePhase::Ready),
                    fault_code: None,
                    fault_message: None,
                    stalled_since: None,
                    last_load: None,
                })
                .collect(),
        }
    }

    fn node(id: &str, groups: Vec<ComputeGroupResponse>) -> MetabolicNodeResponse {
        MetabolicNodeResponse {
            id: id.into(),
            name: format!("{id}-name"),
            status: NodeStatus::Online,
            last_seen_at: None,
            facts: None,
            groups,
            upgrade: NodeUpgradeResponse { last_failure: None },
            lending: None,
        }
    }

    #[test]
    fn given_a_program_on_two_nodes_when_joining_it_with_its_instances_then_each_names_its_node_and_cards()
     {
        let own = |label: &str| GroupDeviceResponse::Own(label.into());
        let nodes = [
            node(
                "gpu-1",
                vec![group(vec![own("cuda:0")], &["support", "triage"])],
            ),
            node("gpu-2", vec![group(vec![own("cuda:1")], &["triage"])]),
            node(
                "gpu-3",
                vec![group(
                    vec![
                        own("cuda:0"),
                        GroupDeviceResponse::Lent {
                            node_id: "gpu-2".into(),
                            label: "cuda:0".into(),
                        },
                    ],
                    &["support"],
                )],
            ),
        ];

        let instances = instances_of(&program("support"), &nodes);

        let placements: Vec<(&str, Vec<&str>)> = instances
            .iter()
            .map(|instance| {
                (
                    instance.node.as_str(),
                    instance.cards.iter().map(String::as_str).collect(),
                )
            })
            .collect();
        assert_eq!(
            placements,
            [
                ("gpu-1-name", vec!["cuda:0"]),
                ("gpu-3-name", vec!["cuda:0", "cuda:0 of gpu-2-name"]),
            ]
        );
    }
}
