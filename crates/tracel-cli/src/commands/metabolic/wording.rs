//! How the tables and details of a cluster call what the Tracel Console tells about it.

use std::time::Duration;

use tracel_client::console::metabolic::{
    InstanceLoadResponse, InstancePhase, MetabolicNodeResponse, MetabolicProgramResponse,
};

use crate::ui::{duration, when};

const SNAKE_CASE_SEPARATOR: char = '_';
const WORD_SEPARATOR: &str = " ";

/// The model version a program serves, such as "acme/weights/qwen3-8b v3".
pub fn model_text(program: &MetabolicProgramResponse) -> String {
    match &program.model_version {
        Some(served) => format!(
            "{}/{}/{} v{}",
            served.namespace, served.project, served.model_name, served.version
        ),
        None => format!("unknown version {}", program.model_version_id),
    }
}

/// What an instance is doing, "loading weights" for `loading_weights`, or nothing when its
/// node reports nothing.
pub fn phase_name(phase: Option<&InstancePhase>) -> String {
    phase
        .map(|phase| {
            phase
                .to_string()
                .replace(SNAKE_CASE_SEPARATOR, WORD_SEPARATOR)
        })
        .unwrap_or_default()
}

/// How a load went, such as "cold start, 5 min 41 s".
pub fn load_text(load: Option<&InstanceLoadResponse>) -> String {
    load.map(took_text).unwrap_or_default()
}

fn took_text(load: &InstanceLoadResponse) -> String {
    let took = duration(Duration::from_millis(load.took_ms));
    match &load.start {
        Some(start) => format!("{start} start, {took}"),
        None => took,
    }
}

/// When the Tracel Console last heard from a node, or nothing when it never has.
pub fn last_seen_text(node: &MetabolicNodeResponse) -> String {
    node.last_seen_at.as_deref().map(when).unwrap_or_default()
}

/// What stops serving when `node` does, such as "support and triage run only on gpu-1, so
/// they will stop serving.", or nothing when `programs` is empty.
pub fn stops_text(node: &str, programs: &[String]) -> Option<String> {
    match programs {
        [] => None,
        [program] => Some(format!(
            "{program} runs only on {node}, so it will stop serving."
        )),
        [rest @ .., last] => Some(format!(
            "{} and {last} run only on {node}, so they will stop serving.",
            rest.join(", ")
        )),
    }
}

pub fn yes_no(flag: bool) -> &'static str {
    match flag {
        true => "yes",
        false => "no",
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::metabolic::{LoadStart, NodeStatus, ServedModelVersionResponse};

    use super::*;
    use crate::commands::metabolic::sample;

    #[rstest]
    #[case::unreported(None, "")]
    #[case::one_word(Some(InstancePhase::Ready), "ready")]
    #[case::several_words(Some(InstancePhase::LoadingWeights), "loading weights")]
    fn given_the_phase_of_an_instance_when_naming_it_then_words_are_spaced_and_none_is_empty(
        #[case] phase: Option<InstancePhase>,
        #[case] expected: &str,
    ) {
        let name = phase_name(phase.as_ref());

        assert_eq!(name, expected);
    }

    #[rstest]
    #[case::never_loaded(None, "")]
    #[case::unknown_start(Some((None, 341_000)), "5 min 41 s")]
    #[case::cold_start(Some((Some(LoadStart::Cold), 341_000)), "cold start, 5 min 41 s")]
    fn given_the_last_load_of_an_instance_when_describing_it_then_it_names_its_start_and_duration(
        #[case] load: Option<(Option<LoadStart>, u64)>,
        #[case] expected: &str,
    ) {
        let load = load.map(|(start, took_ms)| InstanceLoadResponse { start, took_ms });

        let text = load_text(load.as_ref());

        assert_eq!(text, expected);
    }

    #[rstest]
    #[case::served(
        Some(ServedModelVersionResponse {
            namespace: "acme".into(),
            project: "weights".into(),
            model_name: "qwen3-8b".into(),
            version: 3,
        }),
        "acme/weights/qwen3-8b v3"
    )]
    #[case::unknown_to_the_registry(None, "unknown version version-id")]
    fn given_the_model_of_a_program_when_describing_it_then_it_names_the_version_or_its_id(
        #[case] served: Option<ServedModelVersionResponse>,
        #[case] expected: &str,
    ) {
        let mut program = sample::program("support");
        program.model_version = served;
        program.model_version_id = "version-id".into();

        let text = model_text(&program);

        assert_eq!(text, expected);
    }

    #[rstest]
    #[case::nothing(&[], None)]
    #[case::one(&["support"], Some("support runs only on gpu-1, so it will stop serving."))]
    #[case::two(
        &["support", "triage"],
        Some("support and triage run only on gpu-1, so they will stop serving.")
    )]
    #[case::three(
        &["support", "triage", "search"],
        Some("support, triage and search run only on gpu-1, so they will stop serving.")
    )]
    fn given_the_programs_that_stop_with_a_node_when_saying_it_then_they_are_named_in_one_sentence(
        #[case] programs: &[&str],
        #[case] expected: Option<&str>,
    ) {
        let programs: Vec<String> = programs.iter().map(ToString::to_string).collect();

        let text = stops_text("gpu-1", &programs);

        assert_eq!(text.as_deref(), expected);
    }

    #[test]
    fn given_a_node_never_seen_when_saying_when_it_was_last_seen_then_it_says_nothing() {
        let mut never_seen = sample::node("gpu-1", NodeStatus::Offline);
        never_seen.last_seen_at = None;

        let text = last_seen_text(&never_seen);

        assert_eq!(text, "");
    }
}
