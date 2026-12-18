use std::io;

use clap::{Args, ValueEnum};
use tracel_client::console::experiment::request::{
    ExperimentLogQueryRequest, LogLevelRequest, MetadataFilterRequest,
};
use tracel_client::console::experiment::response::ExperimentLogQueryResponse;

use super::log_reader::ExperimentLogReader;
use super::resource::experiment;
use crate::command::{Command, Effect, Project};
use crate::console::{LogFollower, LogPosition, ProjectConsole};
use crate::context::CliContext;
use crate::ui::{Human, Layout, Outcome, Output, Render, list_summary};

/// Show an experiment's logs
///
/// It reads one page of entries, 100 by default. Human output shows them oldest first, and the
/// data holds the page as the Tracel Console returned it. `--after` reads from a sequence
/// number, and `--follow` reads from there, or from the first entry, until the experiment
/// finishes. Neither can be combined with `--from`, `--to` or `--offset`.
#[derive(Args, Debug)]
pub struct ShowExperimentLogs {
    /// Experiment number
    #[arg(value_parser = clap::value_parser!(i32).range(1..))]
    pub num: i32,
    /// Show at most this many entries
    #[arg(long, value_name = "N", default_value_t = 100, value_parser = clap::value_parser!(u32).range(1..))]
    pub limit: u32,
    /// Show only this level; repeat for more
    #[arg(long = "level", value_enum, value_name = "LEVEL")]
    pub levels: Vec<LogLevel>,
    /// Show entries after this sequence number
    #[arg(long, value_name = "SEQ", conflicts_with_all = ["from", "to", "offset"])]
    pub after: Option<u64>,
    /// Show entries from this time
    #[arg(long, value_name = "TIME")]
    pub from: Option<String>,
    /// Show entries up to this time
    #[arg(long, value_name = "TIME")]
    pub to: Option<String>,
    /// Skip this many entries
    #[arg(long, value_name = "N")]
    pub offset: Option<u32>,
    /// Show entries whose message contains this text
    #[arg(long, value_name = "TEXT")]
    pub search: Option<String>,
    /// Show entries with this metadata; repeat for more
    #[arg(long, value_name = "KEY=VALUE", value_parser = parse_metadata_pair)]
    pub metadata: Vec<(String, String)>,
    /// Hide entries with this metadata; repeat for more
    #[arg(long, value_name = "KEY=VALUE", value_parser = parse_metadata_pair)]
    pub metadata_not: Vec<(String, String)>,
    /// Show entries that have this metadata key
    #[arg(long, value_name = "KEY", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub metadata_exists: Vec<String>,
    /// Keep showing new entries until the experiment ends
    #[arg(long, conflicts_with_all = ["from", "to", "offset"])]
    pub follow: bool,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl From<LogLevel> for LogLevelRequest {
    fn from(level: LogLevel) -> Self {
        match level {
            LogLevel::Trace => Self::Trace,
            LogLevel::Debug => Self::Debug,
            LogLevel::Info => Self::Info,
            LogLevel::Warn => Self::Warn,
            LogLevel::Error => Self::Error,
        }
    }
}

fn parse_metadata_pair(value: &str) -> Result<(String, String), String> {
    match value.split_once('=') {
        Some((key, value)) if !key.is_empty() => Ok((key.into(), value.into())),
        _ => Err("Expected KEY=VALUE with a key.".into()),
    }
}

impl Command for ShowExperimentLogs {
    const NAME: &'static str = "logs";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = r#"One page of the log, as the Tracel Console returns it, with its `running`, `items`, `has_more`, `next_cursor` and `total`; with `--follow`, one line per entry, each with `"type":"log"` added, then `{"type":"end","running":false}` once the experiment has finished."#;
    type Scope = Project;
    type Output = Outcome;

    fn layout(&self) -> Layout {
        if self.follow {
            Layout::flow(format!("Follow the logs of experiment {}", self.num))
        } else {
            Layout::Read
        }
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Outcome> {
        let console = project.connect(context)?;
        if self.follow {
            self.follow(&console, context.output())
        } else {
            self.show(&console)
        }
    }
}

impl ShowExperimentLogs {
    /// Write its entries from the start or after `--after`, then the new ones until the
    /// experiment has finished.
    fn follow(&self, console: &ProjectConsole<'_>, output: &Output) -> anyhow::Result<Outcome> {
        let reader = ExperimentLogReader::new(console, self.num, self.request());
        LogFollower::new(reader, output, self.start()).follow()?;
        Ok(Outcome::streamed().ending_on(format!("Experiment {} has finished.", self.num)))
    }

    /// Read one page of its entries.
    fn show(&self, console: &ProjectConsole<'_>) -> anyhow::Result<Outcome> {
        let request = self.request();
        let page = console.find(experiment(self.num), |client, project| {
            client.query_experiment_logs(&project.namespace, &project.name, self.num, request)
        })?;
        Ok(page.into())
    }

    /// Where following starts: after `--after`, else at the first entry.
    fn start(&self) -> LogPosition {
        self.after.map_or(LogPosition::First, LogPosition::After)
    }

    /// What the log is asked for: the entries these arguments pick, after `--after` when
    /// it is given.
    fn request(&self) -> ExperimentLogQueryRequest {
        let equals = self
            .metadata
            .iter()
            .map(|(key, value)| MetadataFilterRequest::Equals {
                key: key.clone(),
                value: value.clone(),
            });
        let not_equals =
            self.metadata_not
                .iter()
                .map(|(key, value)| MetadataFilterRequest::NotEquals {
                    key: key.clone(),
                    value: value.clone(),
                });
        let exists = self
            .metadata_exists
            .iter()
            .map(|key| MetadataFilterRequest::Exists { key: key.clone() });
        ExperimentLogQueryRequest {
            after: self.after,
            from: self.from.clone(),
            to: self.to.clone(),
            limit: Some(self.limit),
            offset: self.offset,
            levels: (!self.levels.is_empty())
                .then(|| self.levels.iter().copied().map(Into::into).collect()),
            search: self.search.clone(),
            metadata_filters: equals.chain(not_equals).chain(exists).collect(),
        }
    }
}

impl Render for ExperimentLogQueryResponse {
    /// Write the entries oldest first, as `--follow` does.
    fn render(&self, out: &mut Human<'_>) -> io::Result<()> {
        let mut entries: Vec<_> = self.items.iter().collect();
        entries.sort_by_key(|entry| entry.seq);
        entries.into_iter().try_for_each(|entry| entry.render(out))
    }

    fn summary(&self) -> Option<String> {
        Some(list_summary(
            self.items.len(),
            self.total,
            ["log entry", "log entries"],
            "No log entries.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use clap::FromArgMatches;
    use rstest::rstest;
    use serde_json::json;
    use tracel_client::console::experiment::response::{
        ExperimentLogItemResponse, LogLevelResponse,
    };

    use super::*;
    use crate::test_support::plain;

    fn logs(args: &[&str]) -> ShowExperimentLogs {
        let command = ShowExperimentLogs::augment_args(clap::Command::new("logs"));
        let matches = command
            .try_get_matches_from(["logs", "42"].iter().chain(args))
            .unwrap_or_else(|error| panic!("{args:?} don't parse: {error}"));
        ShowExperimentLogs::from_arg_matches(&matches).expect("the matches are the command's")
    }

    fn entry(seq: u64, message: &str) -> ExperimentLogItemResponse {
        ExperimentLogItemResponse {
            seq,
            log_level: LogLevelResponse::Warn,
            timestamp: "2026-10-07T00:00:00Z".into(),
            message: message.into(),
            metadata: json!({}),
        }
    }

    #[rstest]
    #[case::after(&["--after", "12"], Some(12))]
    #[case::follow_alone(&["--follow"], None)]
    #[case::neither(&[], None)]
    fn given_arguments_when_asking_for_a_page_of_logs_then_it_goes_after_the_entry_asked_for_only(
        #[case] args: &[&str],
        #[case] after: Option<u64>,
    ) {
        let request = logs(args).request();

        assert_eq!(request.after, after);
    }

    #[test]
    fn given_several_kinds_of_metadata_filters_when_asking_for_logs_then_they_are_equal_then_different_then_present()
     {
        let args = [
            "--metadata-exists",
            "run",
            "--metadata-not",
            "a=1",
            "--metadata",
            "b=2",
        ];

        let request = logs(&args).request();

        let kinds: Vec<&str> = request
            .metadata_filters
            .iter()
            .map(|filter| match filter {
                MetadataFilterRequest::Equals { .. } => "equals",
                MetadataFilterRequest::NotEquals { .. } => "not equals",
                MetadataFilterRequest::Exists { .. } => "exists",
            })
            .collect();
        assert_eq!(kinds, ["equals", "not equals", "exists"]);
    }

    #[test]
    fn given_logs_newest_first_when_writing_them_as_text_then_they_read_oldest_first() {
        let logs = ExperimentLogQueryResponse {
            running: false,
            items: vec![entry(9, "second"), entry(8, "first")],
            has_more: false,
            next_cursor: None,
            total: 2,
        };

        let text = plain(&logs);

        let messages: Vec<&str> = text
            .lines()
            .map(|line| line.rsplit(' ').next().unwrap())
            .collect();
        assert_eq!(messages, ["first", "second"]);
    }
}
