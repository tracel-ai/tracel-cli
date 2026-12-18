use clap::Args;
use serde::Serialize;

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
/// node still holding the tunes sends them.
#[derive(Args, Debug)]
#[command(mut_arg("yes", |yes| yes.help("Delete without asking")))]
pub struct DeleteTuning {
    /// Tuning id
    #[arg(value_name = "TUNING", value_parser = id::tuning)]
    pub tuning: String,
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
        self.confirmation
            .ask_naming(context.terminal(), question(&self.tuning), WARNING, None)?;
        let cluster = ProjectCluster::find(project, context)?;
        cluster.delete_tuning(&self.tuning)?;
        let summary = format!("Deleted tuning {}.", self.tuning);
        let deleted = TuningDeleted {
            id: self.tuning,
            deleted: true,
        };
        Ok(FlowResult::new(deleted, summary))
    }
}

fn question(id: &str) -> Question {
    Question {
        text: format!("Delete tuning {id}?"),
        action: format!("Deleting tuning {id}"),
        verb: DELETE_VERB,
        declined: format!("Tuning {id} was not deleted."),
    }
}

#[cfg(test)]
mod tests {
    use crate::error::{ErrorKind, ErrorReport, classify};
    use crate::test_support::failure;

    #[test]
    fn given_no_terminal_and_no_yes_when_deleting_a_tuning_then_it_needs_yes_before_a_login_and_says_what_it_leads_to()
     {
        let error = failure(&[
            "metabolic",
            "tunings",
            "delete",
            "3fdc6027-7740-4b82-9e80-b39caf8b3aaa",
            "--project",
            "acme/chat",
        ]);

        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::ConfirmationRequired);
        assert!(
            report.message.contains("Every cluster"),
            "{}",
            report.message
        );
        assert!(report.hint.unwrap().contains("--yes"));
    }
}
