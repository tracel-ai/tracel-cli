use chrono::{DateTime, Utc};
use clap::Args;
use clap::builder::NonEmptyStringValueParser;

use super::line::LogLines;
use super::window::{Window, parse_time};
use crate::command::{Command, Effect, Project};
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::context::CliContext;
use crate::ui::Layout;

/// How many of the newest lines are shown unless told.
const LINES_SHOWN: u32 = 100;

/// The most lines the Tracel Console gives in one page.
const LINES_PER_PAGE_MOST: u32 = 1000;

/// Show the lines of the cluster's log in a time range
///
/// Shows the newest lines of the range, oldest first. The range ends at --to, which is now by
/// default, and starts at --from, which is an hour before its end by default. The log is read
/// by range, so there is no following it: ask again for a later one.
///
/// `has_more` is true when older lines of the range match too. A line's `metadata` says what it
/// is about, and its `node` names the node when it has one. A node that the cluster doesn't have
/// fails with `NOT_FOUND`. A cluster that no node has written to yet has an empty log.
#[derive(Args, Debug)]
pub struct ShowLogs {
    /// Show lines from this time, in RFC 3339 (an hour before the end by default)
    #[arg(long, value_name = "TIME", value_parser = parse_time)]
    pub from: Option<DateTime<Utc>>,
    /// Show lines up to this time, in RFC 3339 (now by default)
    #[arg(long, value_name = "TIME", value_parser = parse_time)]
    pub to: Option<DateTime<Utc>>,
    /// Show only the lines of this node, by name or id
    #[arg(long, value_name = "NODE", value_parser = NonEmptyStringValueParser::new())]
    pub node: Option<String>,
    /// Show at most this many of the newest lines of the range
    #[arg(
        long,
        value_name = "N",
        default_value_t = LINES_SHOWN,
        value_parser = clap::value_parser!(u32).range(1..)
    )]
    pub limit: u32,
}

impl Command for ShowLogs {
    const NAME: &'static str = "logs";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = "The newest lines of the range, oldest first, in `items`, each with its `timestamp`, `log_level`, `message` and `metadata` (whose `node`, `instance` and `kind` labels say what it is about), and `has_more`, true when older lines of the range match too. A later range is another call.";
    type Scope = Project;
    type Output = LogLines;

    fn layout(&self) -> Layout {
        Layout::Text
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<LogLines> {
        let window = Window::of(self.from, self.to, Utc::now())?;
        let cluster = ProjectCluster::find(project, context)?;
        let node = self.node_name(&cluster)?;
        let query = window.query(node, self.limit.min(LINES_PER_PAGE_MOST));
        LogLines::newest(cluster.log_pages(query), self.limit as usize)
    }
}

impl ShowLogs {
    /// The name of the node the lines are kept to, which is what they carry. A node that the
    /// cluster doesn't have is not found.
    fn node_name(&self, cluster: &ProjectCluster<'_>) -> anyhow::Result<Option<String>> {
        self.node
            .as_deref()
            .map(|value| Ok(cluster.pick_node(cluster.nodes()?, value)?.name))
            .transpose()
    }
}
