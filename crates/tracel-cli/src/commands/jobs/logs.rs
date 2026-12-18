use clap::Args;

use super::follow::follow_log;
use super::log_reader::JobLogReader;
use super::status::ended;
use crate::command::{Command, Effect, Project};
use crate::console::{LogFollower, LogPosition, ProjectConsole};
use crate::context::CliContext;
use crate::ui::{Layout, Outcome, Output};

/// How many of its last lines following a job starts with, unless told, as `tail -f` does.
const FOLLOW_TAIL_LINES: u32 = 10;

/// Show a job's logs
///
/// Without `--tail` it shows the job's whole log, as `kubectl logs` does. With `--follow` it
/// starts with the last 10 lines, or `--tail` of them, as `tail -f` does, then shows each new
/// line until the job has finished.
#[derive(Args, Debug)]
pub struct ShowJobLogs {
    /// Job number
    #[arg(value_parser = clap::value_parser!(i32).range(1..))]
    pub num: i32,
    /// Show only its last N lines, or start following with them (10 by default)
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..))]
    pub tail: Option<u32>,
    /// Keep showing new lines until it finishes
    #[arg(long)]
    pub follow: bool,
}

impl Command for ShowJobLogs {
    const NAME: &'static str = "logs";
    const EFFECT: Effect = Effect::Read;
    const RETURNS: &'static str = r#"One line per line of the job's log, each with its `seq`, `stream`, `emitted_at` and `message`, and with `--follow` a last `{"type":"end","status":"<status>"}` once the job has finished."#;
    type Scope = Project;
    type Output = Outcome;

    fn layout(&self) -> Layout {
        if self.follow {
            Layout::flow(format!("Follow the logs of job {}", self.num))
        } else {
            Layout::Text
        }
    }

    fn run(self, project: Project, context: &CliContext) -> anyhow::Result<Outcome> {
        let console = project.connect(context)?;
        if self.follow {
            self.follow(&console, context.output())
        } else {
            self.show(&console, context.output())
        }
    }
}

impl ShowJobLogs {
    /// Write its last lines, then its new ones until it has finished.
    fn follow(&self, console: &ProjectConsole<'_>, output: &Output) -> anyhow::Result<Outcome> {
        let start = LogPosition::Last(self.tail.unwrap_or(FOLLOW_TAIL_LINES));
        let status = follow_log(console, output, self.num, start)?;
        Ok(Outcome::streamed().ending_on(ended(self.num, status)))
    }

    /// Write its last lines, or every line, up to its newest.
    fn show(&self, console: &ProjectConsole<'_>, output: &Output) -> anyhow::Result<Outcome> {
        let start = self.tail.map_or(LogPosition::First, LogPosition::Last);
        LogFollower::new(JobLogReader::new(console, self.num), output, start).catch_up()?;
        Ok(Outcome::streamed())
    }
}
