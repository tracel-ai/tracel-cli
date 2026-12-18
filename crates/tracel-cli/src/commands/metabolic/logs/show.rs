use chrono::{DateTime, TimeDelta, Utc};
use clap::Args;
use clap::builder::NonEmptyStringValueParser;

use super::filter::LogFilter;
use super::follow::ClusterLogReader;
use super::line::LogLines;
use super::window::{Window, parse_age, parse_time};
use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::console::{LogFollower, LogPosition};
use crate::context::CliContext;
use crate::ui::{Layout, Outcome};

/// How many lines are shown unless told.
const LINES_SHOWN: u32 = 100;

/// How many of its newest lines following starts with unless told, as `tail -f` does.
const LINES_SHOWN_WHEN_FOLLOWING: u32 = 10;

/// The most lines a read of the log can ask for.
const LINES_MOST: u32 = 1000;

/// Show the cluster's logs
///
/// Shows the newest lines of the last hour, oldest first. --from or --since moves the start of
/// that range and --to its end. --node and --program keep the lines of one node or program, by
/// name or id.
#[derive(Args, Debug)]
pub struct ShowLogs {
    /// Show only the lines of this node
    #[arg(long, value_name = "NODE", value_parser = NonEmptyStringValueParser::new())]
    pub node: Option<String>,
    /// Show only the lines of this program
    #[arg(long, value_name = "PROGRAM", value_parser = NonEmptyStringValueParser::new())]
    pub program: Option<String>,
    /// Show lines from this time, in RFC 3339 (an hour before the end by default)
    #[arg(long, value_name = "TIME", value_parser = parse_time, conflicts_with = "since")]
    pub from: Option<DateTime<Utc>>,
    /// Show lines from this long ago, such as 30m, 2h or 1d
    #[arg(long, value_name = "AGE", value_parser = parse_age)]
    pub since: Option<TimeDelta>,
    /// Show lines up to this time, in RFC 3339 (now by default)
    #[arg(long, value_name = "TIME", value_parser = parse_time, conflicts_with = "follow")]
    pub to: Option<DateTime<Utc>>,
    /// Show at most this many of the newest lines, or start following with them (100, or 10
    /// when following, by default)
    #[arg(
        long,
        value_name = "N",
        value_parser = clap::value_parser!(u32).range(1..=i64::from(LINES_MOST))
    )]
    pub limit: Option<u32>,
    /// Keep showing new lines as they arrive, until interrupted
    #[arg(long)]
    pub follow: bool,
}

impl Command for ShowLogs {
    const NAME: &'static str = "logs";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = r#"The newest lines of the range, oldest first, in `items`, each with its `timestamp`, `log_level`, `message` and `metadata` (whose `node`, `instance` and `kind` labels say what it is about), and `has_more` when older lines match too; with `--follow`, one such line per event as it arrives, each with `"type":"log"` added, and no end."#;
    type Scope = Project;
    type Output = Outcome;

    fn layout(&self) -> Layout {
        if self.follow {
            Layout::flow("Follow the logs of the cluster")
        } else {
            Layout::Text
        }
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Outcome> {
        let window = Window::of(self.from, self.since, self.to, Utc::now())?;
        let cluster = ProjectCluster::find(project, context)?;
        let filter = self.filter(&cluster)?;
        if self.follow {
            self.follow(&cluster, filter, window, context)
        } else {
            self.show(&cluster, &filter, window)
        }
    }
}

impl ShowLogs {
    /// The node and the program the lines are kept to, by name, which is what the lines
    /// carry. One that the cluster doesn't have is not found.
    fn filter(&self, cluster: &ProjectCluster<'_>) -> anyhow::Result<LogFilter> {
        let node = match &self.node {
            Some(value) => Some(cluster.pick_node(cluster.nodes()?, value)?.name),
            None => None,
        };
        let program = match &self.program {
            Some(value) => Some(cluster.pick_program(cluster.programs()?, value)?.name),
            None => None,
        };
        Ok(LogFilter { node, program })
    }

    /// Write the newest lines of the range, then the new ones, until interrupted.
    fn follow(
        &self,
        cluster: &ProjectCluster<'_>,
        filter: LogFilter,
        window: Window,
        context: &CliContext,
    ) -> anyhow::Result<Outcome> {
        let lines = self.limit.unwrap_or(LINES_SHOWN_WHEN_FOLLOWING);
        let reader = ClusterLogReader::new(cluster, filter, window);
        LogFollower::new(reader, context.output(), LogPosition::Last(lines)).follow()?;
        Ok(Outcome::streamed())
    }

    /// Read the newest lines of the range.
    fn show(
        &self,
        cluster: &ProjectCluster<'_>,
        filter: &LogFilter,
        window: Window,
    ) -> anyhow::Result<Outcome> {
        let limit = self.limit.unwrap_or(LINES_SHOWN);
        let page = cluster.logs(&filter.query(window.from, window.to, limit, 0))?;
        let mut items = page.items;
        items.reverse();
        Ok(LogLines {
            items,
            has_more: page.has_more,
        }
        .into())
    }
}
