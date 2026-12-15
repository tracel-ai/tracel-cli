use std::io;

use clap::Args;
use tracel_client::console::metabolic::MetabolicProgramResponse;

use super::model_text;
use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::find_cluster;
use crate::context::CliContext;
use crate::ui::{Human, Listed, Render, Table, list_summary};

/// List the cluster's programs and the model each serves
#[derive(Args, Debug)]
pub struct ListPrograms;

impl Command for ListPrograms {
    const NAME: &'static str = "list";
    const EFFECT: Effect = Effect::Read;
    type Scope = Project;
    type Output = Listed<MetabolicProgramResponse>;

    fn run(
        self,
        project: Project,
        context: &CliContext,
    ) -> anyhow::Result<Listed<MetabolicProgramResponse>> {
        let console = project.connect(context)?;
        let cluster = find_cluster(&console, context)?;
        Ok(console.ask(|_, _| cluster.programs())?.into())
    }
}

impl Render for Listed<MetabolicProgramResponse> {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Table::new(["PROGRAM", "MODEL", "IN USE"])
            .rows(self.items.iter().map(|program| {
                [
                    program.name.clone(),
                    model_text(program),
                    if program.in_use { "yes" } else { "no" }.into(),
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
