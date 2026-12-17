//! Waiting for a bench to report.

use std::time::{Duration, Instant};

use tracel_client::console::metabolic::{BenchPhase, MetabolicNodeBenchWithReportResponse};

use super::wait::WaitForBench;
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::commands::{Poller, Reading};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::{Progress, duration};

/// How a wait stands, as the bench was last read.
#[derive(Debug, PartialEq, Eq)]
enum Standing {
    /// The report arrived.
    Reached,
    /// The bench ended without a report, for this reason.
    Lost(String),
    /// The report has not arrived yet, and this is where the bench is.
    UnderWay(String),
}

fn judge(bench: &MetabolicNodeBenchWithReportResponse) -> Standing {
    let node = bench.bench.node_name.as_deref().unwrap_or("The node");
    match &bench.bench.phase {
        BenchPhase::Reported => Standing::Reached,
        BenchPhase::Refused => Standing::Lost(refusal_text(bench, node)),
        BenchPhase::Lost => Standing::Lost(format!(
            "The bench of {node} was lost: the node stopped naming it, or a newer bench replaced it."
        )),
        BenchPhase::Ordered => Standing::UnderWay(format!("{node} has not taken the bench yet")),
        BenchPhase::Draining => {
            Standing::UnderWay(format!("{node} is finishing its replies in progress"))
        }
        BenchPhase::Pending => Standing::UnderWay(format!("{node} is getting ready to measure")),
        BenchPhase::Running => Standing::UnderWay(format!("{node} is measuring")),
        BenchPhase::Done | BenchPhase::Interrupted => {
            Standing::UnderWay(format!("{node} is sending its report"))
        }
        BenchPhase::Unknown(phase) => Standing::UnderWay(format!("The bench of {node} is {phase}")),
    }
}

fn refusal_text(bench: &MetabolicNodeBenchWithReportResponse, node: &str) -> String {
    match &bench.bench.refusal {
        Some(refusal) => format!("{node} refused the bench: {}", refusal.message),
        None => format!("{node} refused the bench."),
    }
}

/// What a wait saw when it last read its bench.
enum Sighting {
    Reached(Box<MetabolicNodeBenchWithReportResponse>),
    Lost(String),
    /// The report has not arrived yet.
    Pending(String),
}

/// Waits for the bench of a node to report.
pub struct Waiter<'a> {
    cluster: &'a ProjectCluster<'a>,
    interval: Duration,
    timeout: Option<Duration>,
}

impl<'a> Waiter<'a> {
    pub fn new(
        cluster: &'a ProjectCluster<'a>,
        interval: Duration,
        timeout: Option<Duration>,
    ) -> Self {
        Self {
            cluster,
            interval,
            timeout,
        }
    }

    /// Read the bench `id` until its report arrives, and return it as last read. It fails when
    /// the bench ends without a report, and when the time to wait is spent.
    pub fn wait(
        &self,
        id: &str,
        context: &CliContext,
    ) -> anyhow::Result<MetabolicNodeBenchWithReportResponse> {
        let spinner = context
            .terminal()
            .spinner(format!("Waiting for bench {id}"));
        let started = Instant::now();
        let sighting = Poller::new(self.interval, self.timeout)
            .poll(|| Ok(self.reading(self.cluster.bench(id)?, &spinner)));
        spinner.clear();
        match sighting? {
            Sighting::Reached(bench) => Ok(*bench),
            Sighting::Lost(reason) => Err(CliError::new(ErrorKind::Failed, reason).into()),
            Sighting::Pending(standing) => {
                Err(timed_out(&standing, &duration(started.elapsed()), id, context).into())
            }
        }
    }

    /// What `bench` comes to for the wait, saying on `spinner` where a pending bench is.
    fn reading(
        &self,
        bench: MetabolicNodeBenchWithReportResponse,
        spinner: &Progress,
    ) -> Reading<Sighting> {
        match judge(&bench) {
            Standing::Reached => Reading::Settled(Sighting::Reached(Box::new(bench))),
            Standing::Lost(reason) => Reading::Settled(Sighting::Lost(reason)),
            Standing::UnderWay(standing) => {
                spinner.set_message(&standing);
                Reading::Going(Sighting::Pending(standing), self.timeout)
            }
        }
    }
}

/// The error for a wait that is spent while the bench is `standing`, after `waited`.
fn timed_out(standing: &str, waited: &str, id: &str, context: &CliContext) -> CliError {
    CliError::new(ErrorKind::Timeout, format!("{standing} after {waited}.")).with_hint(format!(
        "Wait for it again with `{}`.",
        context.command::<WaitForBench>(&[id])
    ))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::metabolic::BenchRefusalResponse;

    use super::*;
    use crate::commands::metabolic::sample::{bench, unreported};
    use crate::error::{ErrorReport, classify};
    use crate::test_support::context;

    fn in_phase(phase: BenchPhase) -> MetabolicNodeBenchWithReportResponse {
        unreported(bench("bench-1", "gpu-1", phase))
    }

    #[test]
    fn given_a_bench_that_reported_when_judging_it_then_the_wait_is_reached() {
        let standing = judge(&in_phase(BenchPhase::Reported));

        assert_eq!(standing, Standing::Reached);
    }

    #[rstest]
    #[case::ordered(BenchPhase::Ordered)]
    #[case::draining(BenchPhase::Draining)]
    #[case::pending(BenchPhase::Pending)]
    #[case::running(BenchPhase::Running)]
    #[case::done(BenchPhase::Done)]
    #[case::interrupted(BenchPhase::Interrupted)]
    #[case::unknown(BenchPhase::Unknown("paused".into()))]
    fn given_a_bench_the_node_has_not_reported_when_judging_it_then_the_wait_goes_on_naming_the_node(
        #[case] phase: BenchPhase,
    ) {
        let standing = judge(&in_phase(phase));

        assert!(
            matches!(&standing, Standing::UnderWay(text) if text.contains("gpu-1")),
            "{standing:?}"
        );
    }

    #[test]
    fn given_a_bench_the_node_refused_when_judging_it_then_the_wait_is_lost_with_the_reason_it_gave()
     {
        let mut refused = in_phase(BenchPhase::Refused);
        refused.bench.refusal = Some(BenchRefusalResponse {
            code: "no_ready_instance".into(),
            message: "Nothing is ready to measure.".into(),
        });

        let standing = judge(&refused);

        assert!(
            matches!(&standing, Standing::Lost(reason)
                if reason.contains("gpu-1") && reason.contains("Nothing is ready to measure.")),
            "{standing:?}"
        );
    }

    #[rstest]
    #[case::refused_without_a_reason(BenchPhase::Refused)]
    #[case::lost(BenchPhase::Lost)]
    fn given_a_bench_that_ended_without_a_report_when_judging_it_then_the_wait_is_lost_naming_the_node(
        #[case] phase: BenchPhase,
    ) {
        let standing = judge(&in_phase(phase));

        assert!(
            matches!(&standing, Standing::Lost(reason) if reason.contains("gpu-1")),
            "{standing:?}"
        );
    }

    #[test]
    fn given_a_bench_of_a_node_the_cluster_no_longer_holds_when_judging_it_then_the_wait_names_the_node_generally()
     {
        let mut orphan = in_phase(BenchPhase::Running);
        orphan.bench.node_name = None;

        let standing = judge(&orphan);

        assert_eq!(standing, Standing::UnderWay("The node is measuring".into()));
    }

    #[test]
    fn given_a_wait_that_ran_out_when_saying_so_then_it_times_out_and_the_hint_waits_again() {
        let context = context(&["--project", "acme/chat"]);

        let error = timed_out("gpu-1 is measuring", "5 min 0 s", "bench-1", &context);

        let error = anyhow::Error::new(error);
        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::Timeout);
        assert!(
            report.message.contains("gpu-1 is measuring"),
            "{}",
            report.message
        );
        assert!(
            report
                .hint
                .unwrap()
                .contains("tracel metabolic benches wait bench-1 --project acme/chat")
        );
    }
}
