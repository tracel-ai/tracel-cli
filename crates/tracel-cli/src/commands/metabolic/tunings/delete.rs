use clap::Args;
use serde::Serialize;
use uuid::Uuid;

use crate::command::{Command, Confirmation, Effect, Project, Question};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::commands::metabolic::id;
use crate::context::CliContext;
use crate::ui::{FlowResult, Layout};

const DELETE_VERB: &str = "delete it";
const WARNING: &str = "Every cluster of the organization stops receiving it, and a node that still holds its tunes sends them again after its next load.";

/// Delete a tuning, for every cluster of the organization
///
/// The programs that were built from it keep running. Their next load measures again, unless a
/// node still holding the tunes sends them. A tuning that `tunings list` doesn't show fails with
/// `NOT_FOUND`.
#[derive(Args, Debug)]
#[command(mut_arg("yes", |yes| yes.help("Delete without asking")))]
pub struct DeleteTuning {
    /// Tuning id
    #[arg(value_name = "TUNING", value_parser = id::tuning)]
    pub tuning: Uuid,
    #[command(flatten)]
    pub confirmation: Confirmation,
}

#[derive(Serialize)]
pub struct TuningDeleted {
    pub id: String,
    pub deleted: bool,
}

impl Command for DeleteTuning {
    const NAME: &'static str = "delete";
    const EFFECT: Effect = Effect::Destroy;
    const RETURNS: &'static str = "The tuning's `id`, and whether it is `deleted`.";
    type Scope = Project;
    type Output = FlowResult<TuningDeleted>;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Delete tuning {}", self.tuning))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let cluster = ProjectCluster::find(project, context)?;
        cluster.require_tuning(&cluster.tunings()?, self.tuning)?;
        self.confirmation
            .ask_naming(context.terminal(), question(self.tuning), WARNING, None)?;
        cluster.delete_tuning(self.tuning)?;
        let summary = format!("Deleted tuning {}.", self.tuning);
        let deleted = TuningDeleted {
            id: self.tuning.to_string(),
            deleted: true,
        };
        Ok(FlowResult::new(deleted, summary))
    }
}

fn question(id: Uuid) -> Question {
    Question {
        text: format!("Delete tuning {id}?"),
        action: format!("Deleting tuning {id}"),
        verb: DELETE_VERB,
        declined: format!("Tuning {id} was not deleted."),
    }
}
