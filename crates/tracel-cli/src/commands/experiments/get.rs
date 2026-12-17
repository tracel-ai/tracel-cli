use std::io;

use clap::Args;
use tracel_client::console::experiment::response::{ExperimentDetailsResponse, ExperimentStatus};

use super::selector::{ExperimentSelector, parse_experiment};
use super::status::status_name;
use crate::command::{Command, Effect, Project};
use crate::context::CliContext;
use crate::ui::{Details, Human, Render, when};

/// Show an experiment
#[derive(Args, Debug)]
pub struct GetExperiment {
    /// Experiment number, or latest
    #[arg(value_name = "NUM|latest", value_parser = parse_experiment)]
    pub experiment: ExperimentSelector,
}

impl Command for GetExperiment {
    const NAME: &'static str = "get";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = "The experiment, as the Tracel Console describes it.";
    type Scope = Project;
    type Output = ExperimentDetailsResponse;

    fn run(
        self,
        project: Project,
        context: &CliContext,
    ) -> anyhow::Result<ExperimentDetailsResponse> {
        self.experiment.find(&project.connect(context)?)
    }
}

impl Render for ExperimentDetailsResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        Details::new()
            .optional("Name", self.name.as_ref())
            .field("Description", &self.description)
            .field("Created at", when(&self.created_at))
            .field("Created by", &self.created_by.username)
            .section("Config", &self.config)
            .section("Configurations", &self.configurations)
            .section("Attributes", &self.attributes)
            .write(out)
    }

    fn summary(&self) -> Option<String> {
        let number = self.experiment_num;
        Some(match &self.status {
            ExperimentStatus::Completed => format!("Experiment {number} completed."),
            ExperimentStatus::Failed => format!("Experiment {number} failed."),
            status => format!("Experiment {number} is {}.", status_name(status)),
        })
    }
}
