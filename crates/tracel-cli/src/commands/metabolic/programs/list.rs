use std::io;

use clap::Args;
use tracel_client::console::metabolic::MetabolicProgramResponse;

use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::commands::metabolic::wording::{model_text, yes_no};
use crate::context::CliContext;
use crate::ui::{Human, Listed, Render, Table, list_summary};

/// List the cluster's programs and the model each serves
#[derive(Args, Debug)]
pub struct ListPrograms;

impl Command for ListPrograms {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = "The cluster's programs, as the Tracel Console describes them, in `items` with their `total`.";
    type Scope = Project;
    type Output = Listed<MetabolicProgramResponse>;

    fn run(
        self,
        project: Project,
        context: &CliContext,
    ) -> anyhow::Result<Listed<MetabolicProgramResponse>> {
        let cluster = ProjectCluster::find(project, context)?;
        Ok(cluster.programs()?.into())
    }
}

impl Render for Listed<MetabolicProgramResponse> {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["PROGRAM", "MODEL", "IN USE"])
            .rows(self.items.iter().map(|program| {
                [
                    program.name.clone(),
                    model_text(program),
                    yes_no(program.in_use).into(),
                ]
            }))
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        Some(list_summary(
            self.items.len(),
            self.total,
            ["program", "programs"],
            "No programs in this cluster yet.",
        ))
    }
}
