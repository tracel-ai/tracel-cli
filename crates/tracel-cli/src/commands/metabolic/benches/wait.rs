use std::time::Duration;

use clap::Args;
use tracel_client::console::metabolic::MetabolicNodeBenchWithReportResponse;

use super::waiting::Waiter;
use super::wording::reported_text;
use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::commands::metabolic::id;
use crate::context::CliContext;
use crate::ui::{FlowResult, Layout};

/// Wait for a bench to report
///
/// Passes once the node's report has arrived. Fails with `FAILED` when the node refuses the
/// bench, naming its reason, and when the bench is lost because the node stopped naming it or a
/// newer bench replaced it. A bench takes a few minutes.
#[derive(Args, Debug)]
pub struct WaitForBench {
    /// Bench id
    #[arg(value_name = "BENCH", value_parser = id::bench)]
    pub bench: String,
    /// Stop waiting after this many seconds
    #[arg(long, value_name = "SECONDS", value_parser = clap::value_parser!(u64).range(1..))]
    pub timeout: Option<u64>,
    /// Check the bench every this many seconds
    #[arg(long, value_name = "SECONDS", default_value_t = 5, value_parser = clap::value_parser!(u64).range(1..))]
    pub interval: u64,
}

impl Command for WaitForBench {
    const NAME: &'static str = "wait";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str =
        "The bench, as `metabolic benches get` shows it once the wait has ended.";
    type Scope = Project;
    type Output = FlowResult<MetabolicNodeBenchWithReportResponse>;

    fn layout(&self) -> Layout {
        Layout::flow(format!("Wait for bench '{}'", self.bench))
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Self::Output> {
        let cluster = ProjectCluster::find(project, context)?;
        let waiter = Waiter::new(
            &cluster,
            Duration::from_secs(self.interval),
            self.timeout.map(Duration::from_secs),
        );
        let bench = waiter.wait(&self.bench, context)?;
        let summary = reported_text(&bench.bench);
        Ok(FlowResult::new(bench, summary))
    }
}
