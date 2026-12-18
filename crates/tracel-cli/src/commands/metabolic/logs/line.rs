use std::io::{self, Write};

use serde::Serialize;
use tracel_client::console::metabolic::MetabolicLogLineResponse;

use crate::ui::{Human, Render, counted, log_time};

/// The widest a level is written, which `warn` and `info` are padded to.
const LEVEL_WIDTH: usize = 5;

/// How far the lines after the first of a message are indented.
const CONTINUATION: &str = "    ";

/// What a read of the log found, oldest line first.
#[derive(Serialize)]
pub struct LogLines {
    pub items: Vec<MetabolicLogLineResponse>,
    /// Whether older lines match too.
    pub has_more: bool,
}

impl Render for LogLines {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        self.items.iter().try_for_each(|line| line.render(out))
    }

    fn summary(&self) -> Option<String> {
        let lines = counted(self.items.len() as u64, ["log line", "log lines"]);
        Some(match (self.items.is_empty(), self.has_more) {
            (true, _) => "No log lines in this range.".into(),
            (false, true) => format!("Showing the newest {lines}; older ones match too."),
            (false, false) => format!("{lines}."),
        })
    }
}

/// A line is the time it was written, its level and its node, then its message. A message of
/// several lines goes on below, indented.
impl Render for MetabolicLogLineResponse {
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        let mut message = self.message.lines();
        writeln!(
            out,
            "{} {:<LEVEL_WIDTH$} {} {}",
            log_time(&self.timestamp),
            self.log_level,
            self.node().unwrap_or("-"),
            message.next().unwrap_or_default()
        )?;
        message.try_for_each(|line| writeln!(out, "{CONTINUATION}{line}"))
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::json;
    use tracel_client::console::metabolic::MetabolicLogLevel;

    use super::*;
    use crate::test_support::plain;

    fn line(level: MetabolicLogLevel, message: &str) -> MetabolicLogLineResponse {
        MetabolicLogLineResponse {
            timestamp: "2026-12-10T10:02:11Z".into(),
            log_level: level,
            message: message.into(),
            metadata: json!({ "node": "gpu-2", "kind": "event" }),
        }
    }

    fn lines(count: usize, has_more: bool) -> LogLines {
        LogLines {
            items: vec![line(MetabolicLogLevel::Info, "Loaded."); count],
            has_more,
        }
    }

    #[test]
    fn given_a_message_of_several_lines_when_writing_it_as_text_then_the_first_follows_the_node_and_the_others_are_indented()
     {
        let crashed = line(
            MetabolicLogLevel::Error,
            "Worker crashed.\nout of memory\nat decode",
        );

        let text = plain(&crashed);

        assert_eq!(
            text,
            format!(
                "{} error gpu-2 Worker crashed.\n    out of memory\n    at decode\n",
                log_time("2026-12-10T10:02:11Z")
            )
        );
    }

    #[rstest]
    #[case::known(MetabolicLogLevel::Warn, "warn ")]
    #[case::unknown(MetabolicLogLevel::Unknown("fatal".into()), "fatal")]
    fn given_a_level_when_writing_a_line_then_it_is_padded_to_the_widest_and_an_unknown_one_stays_as_written(
        #[case] level: MetabolicLogLevel,
        #[case] expected: &str,
    ) {
        let text = plain(&line(level, "Loaded."));

        assert!(text.contains(&format!(" {expected} gpu-2 ")), "{text}");
    }

    #[rstest]
    #[case::nothing(lines(0, false), "No log lines in this range.")]
    #[case::all_of_them(lines(3, false), "3 log lines.")]
    #[case::the_newest(
        lines(3, true),
        "Showing the newest 3 log lines; older ones match too."
    )]
    fn given_the_lines_a_read_found_when_summing_them_up_then_it_says_whether_older_ones_match(
        #[case] found: LogLines,
        #[case] expected: &str,
    ) {
        let summary = found.summary();

        assert_eq!(summary.as_deref(), Some(expected));
    }
}
