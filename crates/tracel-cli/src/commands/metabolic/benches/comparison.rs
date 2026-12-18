//! Two reports of a node's bench, set side by side pass by pass.

use serde::Serialize;
use tracel_client::console::metabolic::MetabolicNodeBenchWithReportResponse;

use super::report::{Analysis, Outcome, ProgramReport, Report};
use crate::error::CliError;

/// A bench of a node, read.
pub struct ReportedBench {
    pub id: String,
    /// The release of the node program when the bench was ordered, when it was recorded.
    pub release: Option<String>,
    pub report: Report,
}

/// A bench that a comparison is about.
#[derive(Debug, Serialize, PartialEq)]
pub struct BenchRef {
    pub id: String,
    pub release: Option<String>,
}

/// How the passes of a node's programs changed from an earlier bench to a later one.
#[derive(Debug, Serialize, PartialEq)]
pub struct Comparison {
    pub node: String,
    pub before: BenchRef,
    pub after: BenchRef,
    pub programs: Vec<ProgramComparison>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct ProgramComparison {
    pub program: String,
    /// What kept the passes of the program from being compared, such as an analysis that the
    /// node refused.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    pub passes: Vec<PassComparison>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct PassComparison {
    pub pass: String,
    /// The median time of one pass, in milliseconds, when the bench measured it.
    pub before_ms: Option<f64>,
    pub after_ms: Option<f64>,
    /// The change from `before_ms` to `after_ms`, in percent of `before_ms`, rounded, when both
    /// were measured.
    pub change_percent: Option<i64>,
    /// Whether the change is no larger than the spread of the samples, so it may be noise.
    pub within_spread: bool,
    /// Why the node refused the pass, when it did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before_refused: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after_refused: Option<String>,
}

/// What a bench made of a pass.
#[derive(Clone, Debug, PartialEq)]
enum Measure {
    Timed {
        ms: f64,
        /// The slowest sample over the fastest, when the bench took more than one.
        spread: Option<f64>,
    },
    Refused(String),
    Absent,
}

/// The change between two measures of a pass.
#[derive(Debug, PartialEq)]
struct Change {
    percent: Option<i64>,
    within_spread: bool,
}

impl ReportedBench {
    /// Read the report of `bench`.
    pub fn read(bench: &MetabolicNodeBenchWithReportResponse) -> Result<Self, CliError> {
        Ok(Self {
            id: bench.bench.id.clone(),
            release: bench
                .configuration
                .as_ref()
                .and_then(|held| held.release.clone()),
            report: Report::of(bench)?,
        })
    }

    fn reference(&self) -> BenchRef {
        BenchRef {
            id: self.id.clone(),
            release: self.release.clone(),
        }
    }
}

impl Comparison {
    /// Set `after` against `before`: the programs of `before`, then those only `after`
    /// measured, each with its passes in the same order.
    pub fn between(node: &str, before: &ReportedBench, after: &ReportedBench) -> Self {
        let names = |bench: &ReportedBench| -> Vec<String> {
            bench
                .report
                .instances
                .iter()
                .map(|program| program.name.clone())
                .collect()
        };
        let programs = union(&names(before), &names(after))
            .into_iter()
            .map(|name| {
                ProgramComparison::between(
                    &name,
                    program_of(&before.report, &name),
                    program_of(&after.report, &name),
                )
            })
            .collect();
        Self {
            node: node.to_string(),
            before: before.reference(),
            after: after.reference(),
            programs,
        }
    }

    /// What a program's table is about, such as "support on gpu-1, release v0.3.16 -> v0.3.17".
    pub fn heading(&self, program: &ProgramComparison) -> String {
        let before = self.before.release.as_deref().unwrap_or("unknown");
        let after = self.after.release.as_deref().unwrap_or("unknown");
        match before == after {
            true => format!("{} on {}, release {before}", program.program, self.node),
            false => format!(
                "{} on {}, release {before} -> {after}",
                program.program, self.node
            ),
        }
    }
}

impl ProgramComparison {
    fn between(name: &str, before: Option<&ProgramReport>, after: Option<&ProgramReport>) -> Self {
        let before_measures = measures(before);
        let after_measures = measures(after);
        let passes = union(&names_of(&before_measures), &names_of(&after_measures))
            .into_iter()
            .map(|pass| {
                PassComparison::between(
                    &pass,
                    measure_of(&before_measures, &pass),
                    measure_of(&after_measures, &pass),
                )
            })
            .collect();
        Self {
            program: name.to_string(),
            notes: note(before, "before")
                .into_iter()
                .chain(note(after, "after"))
                .collect(),
            passes,
        }
    }
}

impl PassComparison {
    fn between(pass: &str, before: Measure, after: Measure) -> Self {
        let change = Change::between(&before, &after);
        Self {
            pass: pass.to_string(),
            before_ms: before.ms(),
            after_ms: after.ms(),
            change_percent: change.percent,
            within_spread: change.within_spread,
            before_refused: before.refusal(),
            after_refused: after.refusal(),
        }
    }

    /// What the table's change column says: "within spread", or the signed percent.
    pub fn change_text(&self) -> String {
        match (self.within_spread, self.change_percent) {
            (true, _) => "within spread".to_string(),
            (false, Some(0)) => "0%".to_string(),
            (false, Some(percent)) => format!("{percent:+}%"),
            (false, None) => String::new(),
        }
    }
}

impl Measure {
    fn ms(&self) -> Option<f64> {
        match self {
            Self::Timed { ms, .. } => Some(*ms),
            Self::Refused(_) | Self::Absent => None,
        }
    }

    fn refusal(&self) -> Option<String> {
        match self {
            Self::Refused(reason) => Some(reason.clone()),
            Self::Timed { .. } | Self::Absent => None,
        }
    }
}

impl Change {
    const NONE: Self = Self {
        percent: None,
        within_spread: false,
    };

    /// The change from `before` to `after`. A change is within spread when the slower time over
    /// the faster one is no more than the larger spread of the two, and a pass measured once on
    /// both sides has no spread to say so.
    fn between(before: &Measure, after: &Measure) -> Self {
        let (
            Measure::Timed {
                ms: before_ms,
                spread: before_spread,
            },
            Measure::Timed {
                ms: after_ms,
                spread: after_spread,
            },
        ) = (before, after)
        else {
            return Self::NONE;
        };
        if *before_ms <= 0.0 || *after_ms <= 0.0 {
            return Self::NONE;
        }
        let slower_over_faster = before_ms.max(*after_ms) / before_ms.min(*after_ms);
        let spread = [*before_spread, *after_spread]
            .into_iter()
            .flatten()
            .reduce(f64::max);
        Self {
            percent: Some(((after_ms / before_ms - 1.0) * 100.0).round() as i64),
            within_spread: spread.is_some_and(|spread| slower_over_faster <= spread),
        }
    }
}

fn program_of<'a>(report: &'a Report, name: &str) -> Option<&'a ProgramReport> {
    report.instances.iter().find(|program| program.name == name)
}

/// The passes `program` measured, named, or none when it was not analyzed.
fn measures(program: Option<&ProgramReport>) -> Vec<(String, Measure)> {
    let Some(ProgramReport {
        analysis: Analysis::Analyzed { passes },
        ..
    }) = program
    else {
        return Vec::new();
    };
    passes
        .iter()
        .map(|pass| {
            let measure = match &pass.outcome {
                Outcome::Measured {
                    wall_seconds,
                    spread,
                } => Measure::Timed {
                    ms: wall_seconds * 1000.0,
                    spread: *spread,
                },
                Outcome::Refused { reason } => Measure::Refused(reason.clone()),
                Outcome::Unknown => Measure::Absent,
            };
            (pass.pass.name(), measure)
        })
        .collect()
}

fn names_of(measures: &[(String, Measure)]) -> Vec<String> {
    measures.iter().map(|(name, _)| name.clone()).collect()
}

fn measure_of(measures: &[(String, Measure)], name: &str) -> Measure {
    measures
        .iter()
        .find(|(seen, _)| seen == name)
        .map_or(Measure::Absent, |(_, measure)| measure.clone())
}

/// Why `program`, as the bench `side` read it, has no passes to compare.
fn note(program: Option<&ProgramReport>, side: &str) -> Option<String> {
    match program.map(|program| &program.analysis) {
        Some(Analysis::Analyzed { .. }) => None,
        Some(Analysis::Refused { reason }) => Some(format!("It was refused {side}: {reason}")),
        Some(Analysis::Unknown) => Some(format!(
            "How it was measured {side} isn't one this release reads."
        )),
        None => Some(format!("It wasn't measured {side}.")),
    }
}

/// The items of `before`, then those only in `after`, each once.
fn union<T: PartialEq + Clone>(before: &[T], after: &[T]) -> Vec<T> {
    let mut all: Vec<T> = Vec::new();
    for item in before.iter().chain(after) {
        if !all.contains(item) {
            all.push(item.clone());
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::{Value, json};

    use super::*;
    use crate::commands::metabolic::sample::reported_bench;

    fn timed(ms: f64, spread: Option<f64>) -> Measure {
        Measure::Timed { ms, spread }
    }

    #[rstest]
    #[case::faster_than_the_spread(timed(18.4, Some(1.02)), timed(15.1, Some(1.03)), Some(-18), false)]
    #[case::slower_than_the_spread(
        timed(12.3, Some(1.02)),
        timed(13.2, Some(1.02)),
        Some(7),
        false
    )]
    #[case::inside_the_spread(timed(12.3, Some(1.05)), timed(12.4, Some(1.04)), Some(1), true)]
    #[case::exactly_the_spread(timed(10.0, Some(1.25)), timed(12.5, Some(1.1)), Some(25), true)]
    #[case::inside_the_spread_of_one_side_only(
        timed(10.0, None),
        timed(10.5, Some(1.1)),
        Some(5),
        true
    )]
    #[case::unchanged_without_a_spread(timed(10.0, None), timed(10.0, None), Some(0), false)]
    #[case::without_a_spread_on_either_side(timed(12.3, None), timed(13.2, None), Some(7), false)]
    #[case::refused_before(Measure::Refused("too large".into()), timed(13.2, None), None, false)]
    #[case::absent_after(timed(12.3, None), Measure::Absent, None, false)]
    #[case::no_time_before(timed(0.0, Some(1.5)), timed(13.2, Some(1.5)), None, false)]
    fn given_a_pass_measured_twice_when_comparing_then_the_change_is_a_rounded_percent_and_noise_is_within_spread(
        #[case] before: Measure,
        #[case] after: Measure,
        #[case] percent: Option<i64>,
        #[case] within_spread: bool,
    ) {
        let change = Change::between(&before, &after);

        assert_eq!(
            change,
            Change {
                percent,
                within_spread
            }
        );
    }

    fn compared(within_spread: bool, change_percent: Option<i64>) -> PassComparison {
        PassComparison {
            pass: "Decode at 512 tokens".into(),
            before_ms: None,
            after_ms: None,
            change_percent,
            within_spread,
            before_refused: None,
            after_refused: None,
        }
    }

    #[rstest]
    #[case::within_spread(true, Some(1), "within spread")]
    #[case::faster(false, Some(-18), "-18%")]
    #[case::slower(false, Some(7), "+7%")]
    #[case::unchanged(false, Some(0), "0%")]
    #[case::not_compared(false, None, "")]
    fn given_the_change_of_a_pass_when_writing_it_then_it_is_signed_or_called_out_as_within_spread(
        #[case] within_spread: bool,
        #[case] percent: Option<i64>,
        #[case] expected: &str,
    ) {
        let text = compared(within_spread, percent).change_text();

        assert_eq!(text, expected);
    }

    fn pass(tokens: u64, seconds: f64) -> Value {
        json!({
            "pass": {"pass": "prefill", "context": 0, "tokens": tokens},
            "outcome": {"breakdown": "measured", "wall_seconds": seconds, "spread": 1.05}
        })
    }

    fn analyzed(name: &str, passes: Vec<Value>) -> Value {
        json!({"name": name, "analysis": {"analysis": "analyzed", "passes": passes}})
    }

    fn bench(id: &str, release: &str, programs: Vec<Value>) -> ReportedBench {
        let report = json!({"format": 1, "instances": programs});
        ReportedBench::read(&reported_bench(id, "gpu-1", release, 1, report)).unwrap()
    }

    fn pass_names(program: &ProgramComparison) -> Vec<&str> {
        program
            .passes
            .iter()
            .map(|pass| pass.pass.as_str())
            .collect()
    }

    #[test]
    fn given_two_benches_measuring_different_passes_when_comparing_then_each_pass_is_kept_once_before_s_first()
     {
        let before = bench(
            "bench-1",
            "v0.3.16",
            vec![analyzed(
                "support",
                vec![pass(128, 0.010), pass(512, 0.020)],
            )],
        );
        let after = bench(
            "bench-2",
            "v0.3.17",
            vec![analyzed(
                "support",
                vec![pass(512, 0.018), pass(2048, 0.080)],
            )],
        );

        let comparison = Comparison::between("gpu-1", &before, &after);

        let support = &comparison.programs[0];
        assert_eq!(
            pass_names(support),
            [
                "Prefill of 128 tokens",
                "Prefill of 512 tokens",
                "Prefill of 2048 tokens"
            ]
        );
        let times: Vec<(Option<f64>, Option<f64>)> = support
            .passes
            .iter()
            .map(|pass| (pass.before_ms, pass.after_ms))
            .collect();
        assert_eq!(
            times,
            [
                (Some(10.0), None),
                (Some(20.0), Some(18.0)),
                (None, Some(80.0))
            ]
        );
        assert_eq!(support.passes[1].change_percent, Some(-10));
    }

    #[test]
    fn given_a_program_only_one_bench_measured_when_comparing_then_it_is_kept_and_says_which_bench_missed_it()
     {
        let before = bench(
            "bench-1",
            "v0.3.16",
            vec![analyzed("support", vec![pass(512, 0.020)])],
        );
        let after = bench(
            "bench-2",
            "v0.3.17",
            vec![
                analyzed("support", vec![pass(512, 0.018)]),
                analyzed("triage", vec![pass(512, 0.030)]),
            ],
        );

        let comparison = Comparison::between("gpu-1", &before, &after);

        let programs: Vec<&str> = comparison
            .programs
            .iter()
            .map(|p| p.program.as_str())
            .collect();
        assert_eq!(programs, ["support", "triage"]);
        assert!(comparison.programs[0].notes.is_empty());
        assert_eq!(comparison.programs[1].notes.len(), 1);
        assert!(comparison.programs[1].notes[0].contains("before"));
        assert_eq!(comparison.programs[1].passes[0].before_ms, None);
    }

    #[test]
    fn given_a_program_the_node_refused_to_analyze_when_comparing_then_a_note_gives_its_reason_and_its_passes_come_from_the_other_bench()
     {
        let before = bench(
            "bench-1",
            "v0.3.16",
            vec![analyzed("support", vec![pass(512, 0.020)])],
        );
        let after = bench(
            "bench-2",
            "v0.3.17",
            vec![json!({
                "name": "support",
                "analysis": {"analysis": "refused", "reason": "nothing loaded"}
            })],
        );

        let comparison = Comparison::between("gpu-1", &before, &after);

        let support = &comparison.programs[0];
        assert!(support.notes[0].contains("after"), "{:?}", support.notes);
        assert!(
            support.notes[0].contains("nothing loaded"),
            "{:?}",
            support.notes
        );
        assert_eq!(support.passes[0].before_ms, Some(20.0));
        assert_eq!(support.passes[0].after_ms, None);
    }

    #[test]
    fn given_a_pass_the_node_refused_when_comparing_then_its_reason_is_kept_and_nothing_is_compared()
     {
        let refused = json!({
            "pass": {"pass": "prefill", "context": 0, "tokens": 512},
            "outcome": {"breakdown": "refused", "reason": "too large"}
        });
        let before = bench(
            "bench-1",
            "v0.3.16",
            vec![analyzed("support", vec![refused])],
        );
        let after = bench(
            "bench-2",
            "v0.3.17",
            vec![analyzed("support", vec![pass(512, 0.018)])],
        );

        let comparison = Comparison::between("gpu-1", &before, &after);

        let compared = &comparison.programs[0].passes[0];
        assert_eq!(compared.before_refused.as_deref(), Some("too large"));
        assert_eq!(compared.change_percent, None);
    }

    #[rstest]
    #[case::the_same_release(Some("v0.3.17"), Some("v0.3.17"), "support on gpu-1, release v0.3.17")]
    #[case::two_releases(
        Some("v0.3.16"),
        Some("v0.3.17"),
        "support on gpu-1, release v0.3.16 -> v0.3.17"
    )]
    #[case::a_release_not_recorded(
        None,
        Some("v0.3.17"),
        "support on gpu-1, release unknown -> v0.3.17"
    )]
    fn given_the_releases_of_two_benches_when_heading_a_program_then_the_same_release_is_said_once(
        #[case] before: Option<&str>,
        #[case] after: Option<&str>,
        #[case] expected: &str,
    ) {
        let mut earlier = bench("bench-1", "x", vec![analyzed("support", Vec::new())]);
        earlier.release = before.map(String::from);
        let mut later = bench("bench-2", "x", vec![analyzed("support", Vec::new())]);
        later.release = after.map(String::from);
        let comparison = Comparison::between("gpu-1", &earlier, &later);

        let heading = comparison.heading(&comparison.programs[0]);

        assert_eq!(heading, expected);
    }
}
