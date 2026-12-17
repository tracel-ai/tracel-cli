//! Version 1 of the report a node sends for a bench, read as far as the CLI shows and compares
//! it.

use serde::Deserialize;
use tracel_client::console::metabolic::MetabolicNodeBenchWithReportResponse;

use crate::error::{CliError, ErrorKind};

/// The version of the report that the CLI reads.
pub const READ_VERSION: u32 = 1;

/// What a bench measured, program by program.
#[derive(Debug, Deserialize)]
pub struct Report {
    #[serde(default)]
    pub instances: Vec<ProgramReport>,
}

/// A program of the node, as the bench measured it.
#[derive(Debug, Deserialize)]
pub struct ProgramReport {
    pub name: String,
    pub analysis: Analysis,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "analysis", rename_all = "snake_case")]
pub enum Analysis {
    Analyzed {
        #[serde(default)]
        passes: Vec<PassReport>,
    },
    Refused {
        reason: String,
    },
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Deserialize)]
pub struct PassReport {
    pub pass: PassId,
    pub outcome: Outcome,
}

/// What a pass runs, as the report names it: the kind of pass, and the sizes it ran at.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PassId {
    pub pass: String,
    #[serde(default)]
    pub context: u64,
    #[serde(default)]
    pub tokens: u64,
    #[serde(default = "one")]
    pub batch: u64,
    #[serde(default = "one")]
    pub width: u64,
}

fn one() -> u64 {
    1
}

#[derive(Debug, Deserialize)]
#[serde(tag = "breakdown", rename_all = "snake_case")]
pub enum Outcome {
    Measured {
        /// The median time of one pass.
        wall_seconds: f64,
        /// The slowest sample over the fastest, absent for a single sample.
        #[serde(default)]
        spread: Option<f64>,
    },
    Refused {
        reason: String,
    },
    #[serde(other)]
    Unknown,
}

impl PassId {
    /// The pass in words, such as "Prefill of 512 tokens" or "Decode of 4 at 512 tokens".
    pub fn name(&self) -> String {
        let tokens = self.tokens;
        match (self.pass.as_str(), self.context, self.batch, self.width) {
            ("prefill", 0, _, _) => format!("Prefill of {tokens} tokens"),
            ("prefill", context, _, _) => {
                format!("Prefill of {tokens} tokens after {context} cached")
            }
            ("decode", context, 1, 1) => format!("Decode at {context} tokens"),
            ("decode", context, batch, 1) => format!("Decode of {batch} at {context} tokens"),
            ("decode", context, 1, width) => {
                format!("Verification ×{width} at {context} tokens")
            }
            ("decode", context, batch, width) => {
                format!("Verification ×{width} of {batch} at {context} tokens")
            }
            (other, ..) => format!("Unknown pass '{other}'"),
        }
    }
}

impl Report {
    /// The report of `bench`. It fails when the bench has no report, when the report is of a
    /// version the CLI doesn't read, and when it doesn't read as its version says.
    pub fn of(bench: &MetabolicNodeBenchWithReportResponse) -> Result<Self, CliError> {
        let id = &bench.bench.id;
        let Some(report) = &bench.report else {
            return Err(CliError::new(
                ErrorKind::NotFound,
                format!("Bench {id} has no report."),
            ));
        };
        match bench.bench.report_format {
            Some(READ_VERSION) => serde_json::from_value(report.clone()).map_err(|error| {
                CliError::new(
                    ErrorKind::Internal,
                    format!(
                        "The report of bench {id} doesn't read as version {READ_VERSION}: {error}."
                    ),
                )
            }),
            other => Err(unread_version(id, other)),
        }
    }
}

/// The error for a report of a version other than the one the CLI reads.
fn unread_version(id: &str, version: Option<u32>) -> CliError {
    let found = version.map_or("an unknown version".to_string(), |version| {
        format!("version {version}")
    });
    CliError::new(
        ErrorKind::UpdateRequired,
        format!(
            "The report of bench {id} is {found}, and this release reads version {READ_VERSION}."
        ),
    )
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::{Value, json};
    use tracel_client::console::metabolic::BenchPhase;

    use super::*;
    use crate::commands::metabolic::sample::{bench, reported_bench, unreported};
    use crate::error::{ErrorReport, classify};

    fn version_1() -> Value {
        json!({
            "format": 1,
            "phase": "done",
            "instances": [
                {
                    "name": "support",
                    "instance_id": "i-1",
                    "analysis": {
                        "analysis": "analyzed",
                        "environment": {"version": "0.4"},
                        "passes": [
                            {
                                "pass": {"pass": "prefill", "context": 0, "tokens": 512},
                                "outcome": {
                                    "breakdown": "measured",
                                    "wall_seconds": 0.0184,
                                    "spread": 1.05,
                                    "tree": {},
                                    "table": "",
                                    "measurement": {}
                                }
                            },
                            {
                                "pass": {"pass": "decode", "context": 512, "batch": 1},
                                "outcome": {"breakdown": "refused", "reason": "too large"}
                            }
                        ]
                    }
                },
                {
                    "name": "triage",
                    "instance_id": "i-2",
                    "analysis": {"analysis": "refused", "reason": "nothing loaded"}
                }
            ]
        })
    }

    fn read(format: u32, report: Value) -> Result<Report, CliError> {
        Report::of(&reported_bench(
            "bench-1", "gpu-1", "v0.3.17", format, report,
        ))
    }

    #[test]
    fn given_a_report_of_version_1_when_reading_it_then_programs_and_their_passes_are_read() {
        let report = read(1, version_1()).unwrap();

        let programs: Vec<&str> = report.instances.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(programs, ["support", "triage"]);
        let Analysis::Analyzed { passes } = &report.instances[0].analysis else {
            panic!("support was analyzed");
        };
        assert_eq!(passes[0].pass.name(), "Prefill of 512 tokens");
        assert!(matches!(
            passes[0].outcome,
            Outcome::Measured { wall_seconds, spread: Some(spread) }
                if wall_seconds == 0.0184 && spread == 1.05
        ));
        assert!(matches!(&passes[1].outcome, Outcome::Refused { reason } if reason == "too large"));
        assert!(matches!(
            &report.instances[1].analysis,
            Analysis::Refused { reason } if reason == "nothing loaded"
        ));
    }

    #[test]
    fn given_a_report_with_kinds_this_release_does_not_know_when_reading_it_then_they_read_as_unknown()
     {
        let report = read(
            1,
            json!({
                "instances": [{
                    "name": "support",
                    "analysis": {
                        "analysis": "analyzed",
                        "passes": [{
                            "pass": {"pass": "embed", "tokens": 8},
                            "outcome": {"breakdown": "skipped"}
                        }]
                    }
                }, {
                    "name": "triage",
                    "analysis": {"analysis": "estimated"}
                }]
            }),
        )
        .unwrap();

        let Analysis::Analyzed { passes } = &report.instances[0].analysis else {
            panic!("support was analyzed");
        };
        assert_eq!(passes[0].pass.name(), "Unknown pass 'embed'");
        assert!(matches!(passes[0].outcome, Outcome::Unknown));
        assert!(matches!(report.instances[1].analysis, Analysis::Unknown));
    }

    #[rstest]
    #[case::a_later_version(2)]
    #[case::an_earlier_one(0)]
    fn given_a_report_of_another_version_when_reading_it_then_it_asks_for_an_update_naming_the_bench_and_the_version(
        #[case] format: u32,
    ) {
        let error = read(format, version_1()).unwrap_err();

        let error = anyhow::Error::new(error);
        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::UpdateRequired);
        assert!(report.message.contains("bench-1"), "{}", report.message);
        assert!(
            report.message.contains(&format!("version {format}")),
            "{}",
            report.message
        );
    }

    #[test]
    fn given_a_report_of_no_known_version_when_reading_it_then_it_asks_for_an_update() {
        let mut unversioned = reported_bench("bench-1", "gpu-1", "v0.3.17", 1, version_1());
        unversioned.bench.report_format = None;

        let error = Report::of(&unversioned).unwrap_err();

        assert_eq!(error.kind, ErrorKind::UpdateRequired);
    }

    #[test]
    fn given_a_bench_without_a_report_when_reading_it_then_it_is_not_found() {
        let waiting = unreported(bench("bench-1", "gpu-1", BenchPhase::Running));

        let error = Report::of(&waiting).unwrap_err();

        assert_eq!(error.kind, ErrorKind::NotFound);
        assert!(error.to_string().contains("bench-1"), "{error}");
    }

    #[test]
    fn given_a_report_that_is_not_shaped_as_its_version_says_when_reading_it_then_it_is_an_internal_error()
     {
        let error = read(1, json!({"instances": "none"})).unwrap_err();

        assert_eq!(error.kind, ErrorKind::Internal);
        assert!(error.to_string().contains("bench-1"), "{error}");
    }

    fn pass(kind: &str, context: u64, tokens: u64, batch: u64, width: u64) -> PassId {
        PassId {
            pass: kind.into(),
            context,
            tokens,
            batch,
            width,
        }
    }

    #[rstest]
    #[case::prefill_of_a_prompt(pass("prefill", 0, 512, 1, 1), "Prefill of 512 tokens")]
    #[case::prefill_after_cached_tokens(
        pass("prefill", 1024, 512, 1, 1),
        "Prefill of 512 tokens after 1024 cached"
    )]
    #[case::decode_of_one_user(pass("decode", 512, 0, 1, 1), "Decode at 512 tokens")]
    #[case::decode_of_several_users(pass("decode", 512, 0, 4, 1), "Decode of 4 at 512 tokens")]
    #[case::verification_of_a_draft(pass("decode", 512, 0, 1, 5), "Verification ×5 at 512 tokens")]
    #[case::verification_of_several_users(
        pass("decode", 512, 0, 4, 5),
        "Verification ×5 of 4 at 512 tokens"
    )]
    #[case::a_kind_this_release_does_not_know(pass("embed", 0, 8, 1, 1), "Unknown pass 'embed'")]
    fn given_a_pass_when_naming_it_then_it_reads_as_the_tracel_console_names_it(
        #[case] pass: PassId,
        #[case] expected: &str,
    ) {
        let name = pass.name();

        assert_eq!(name, expected);
    }
}
