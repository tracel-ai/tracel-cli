//! How the commands of the benches call what the Tracel Console tells about them.

use tracel_client::console::metabolic::MetabolicNodeBenchResponse;

use crate::ui::elapsed;

/// What a wait ends on: the node's report, and how long after the order it arrived when that is
/// known.
pub fn reported_text(bench: &MetabolicNodeBenchResponse) -> String {
    let node = bench.node_name.as_deref().unwrap_or("The node");
    let after = bench
        .reported_at
        .as_deref()
        .and_then(|reported| elapsed(&bench.requested_at, Some(reported)));
    match after {
        Some(after) => format!("{node} reported its bench after {after}."),
        None => format!("{node} reported its bench."),
    }
}

/// A time in milliseconds, such as "18.4 ms", or in seconds from 1000 ms, such as "1.25 s".
pub fn ms_text(ms: f64) -> String {
    match ms >= 1000.0 {
        true => format!("{:.2} s", ms / 1000.0),
        false => format!("{ms:.1} ms"),
    }
}

/// How much the samples of a pass differed, the slowest over the fastest, such as "1.04x", or
/// nothing for a pass measured once.
pub fn spread_text(spread: Option<f64>) -> String {
    spread
        .map(|spread| format!("{spread:.2}x"))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::metabolic::BenchPhase;

    use super::*;

    fn bench(reported_at: Option<&str>) -> MetabolicNodeBenchResponse {
        MetabolicNodeBenchResponse {
            id: "bench-1".into(),
            node_id: "id-of-gpu-1".into(),
            node_name: Some("gpu-1".into()),
            requested_by: None,
            requested_at: "2026-12-16T09:00:00Z".into(),
            phase: BenchPhase::Reported,
            refusal: None,
            reported_at: reported_at.map(String::from),
            report_format: Some(1),
        }
    }

    #[rstest]
    #[case::milliseconds(18.4, "18.4 ms")]
    #[case::just_under_a_second(999.94, "999.9 ms")]
    #[case::a_second(1000.0, "1.00 s")]
    #[case::seconds(1234.0, "1.23 s")]
    fn given_a_time_in_milliseconds_when_writing_it_then_it_is_in_seconds_from_a_thousand(
        #[case] ms: f64,
        #[case] expected: &str,
    ) {
        let text = ms_text(ms);

        assert_eq!(text, expected);
    }

    #[rstest]
    #[case::measured_once(None, "")]
    #[case::sampled(Some(1.0449), "1.04x")]
    fn given_the_spread_of_a_pass_when_writing_it_then_it_is_a_ratio_and_a_pass_measured_once_has_none(
        #[case] spread: Option<f64>,
        #[case] expected: &str,
    ) {
        let text = spread_text(spread);

        assert_eq!(text, expected);
    }

    #[rstest]
    #[case::with_the_time_it_took(
        Some("2026-12-16T09:04:10Z"),
        "gpu-1 reported its bench after 4 min 10 s."
    )]
    #[case::without_a_time(None, "gpu-1 reported its bench.")]
    #[case::with_a_time_that_does_not_read(Some("later"), "gpu-1 reported its bench.")]
    fn given_a_bench_that_reported_when_saying_so_then_it_names_the_node_and_how_long_it_took(
        #[case] reported_at: Option<&str>,
        #[case] expected: &str,
    ) {
        let text = reported_text(&bench(reported_at));

        assert_eq!(text, expected);
    }
}
