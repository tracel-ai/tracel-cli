use std::collections::HashMap;

use chrono::{DateTime, TimeDelta, Utc};
use serde::Serialize;
use tracel_client::console::metabolic::MetabolicLogLineResponse;

use super::filter::LogFilter;
use super::window::Window;
use crate::commands::metabolic::cluster::ProjectCluster;
use crate::console::{LogPage, LogPosition, LogReader, Numbered};
use crate::ui::{Human, Render};

/// How far before its newest line a followed log is read again, since a node reports a line
/// some time after it wrote it.
const LATENESS: TimeDelta = TimeDelta::seconds(30);

/// How many lines a followed log is read in at a time, when it holds more than one page of
/// what it is read for.
const PAGE_LINES: u32 = 200;

/// How far past now a followed log is read, so that a clock of this machine that is behind
/// the Tracel Console's doesn't hide the newest lines.
const CLOCK_SLACK: TimeDelta = TimeDelta::hours(1);

/// A line of a followed log, numbered in the order it is written, since the Tracel Console
/// numbers none.
#[derive(Serialize)]
pub struct FollowedLine {
    #[serde(flatten)]
    line: MetabolicLogLineResponse,
    #[serde(skip)]
    number: u64,
}

impl Numbered for FollowedLine {
    fn number(&self) -> u64 {
        self.number
    }
}

impl Render for FollowedLine {
    fn render(&self, out: &mut Human<'_>) -> std::io::Result<()> {
        self.line.render(out)
    }
}

/// Reads the log of a cluster as it grows. The Tracel Console answers for a range of time
/// only, so each read goes back to a little before the newest line written, and skips the
/// lines it has written. A followed log never ends.
pub struct ClusterLogReader<'a> {
    cluster: &'a ProjectCluster<'a>,
    filter: LogFilter,
    window: Window,
    written: Written,
    numbered: u64,
}

impl<'a> ClusterLogReader<'a> {
    /// Read the lines `filter` keeps, from the start of `window`.
    pub fn new(cluster: &'a ProjectCluster<'a>, filter: LogFilter, window: Window) -> Self {
        Self {
            cluster,
            filter,
            window,
            written: Written::starting_at(window.from),
            numbered: 0,
        }
    }

    /// The newest `lines` of the window, which a follow starts with.
    fn newest(&mut self, lines: u32) -> anyhow::Result<Vec<MetabolicLogLineResponse>> {
        let query = self.filter.query(self.window.from, self.until(), lines, 0);
        let page = self.cluster.logs(&query)?;
        let mut found = page.items;
        found.reverse();
        if page.has_more {
            self.written.skip_before(&found)?;
        }
        Ok(found)
    }

    /// Every line from `from` on, oldest first.
    fn since(&self, from: DateTime<Utc>) -> anyhow::Result<Vec<MetabolicLogLineResponse>> {
        let until = self.until();
        let mut found = Vec::new();
        loop {
            let query = self
                .filter
                .query(from, until, PAGE_LINES, found.len() as u32);
            let page = self.cluster.logs(&query)?;
            anyhow::ensure!(
                !page.items.is_empty() || !page.has_more,
                "The Tracel Console sent more log lines without any."
            );
            found.extend(page.items);
            if !page.has_more {
                found.reverse();
                return Ok(found);
            }
        }
    }

    fn until(&self) -> DateTime<Utc> {
        Utc::now() + CLOCK_SLACK
    }

    fn number(&mut self, lines: Vec<MetabolicLogLineResponse>) -> Vec<FollowedLine> {
        lines
            .into_iter()
            .map(|line| {
                self.numbered += 1;
                FollowedLine {
                    line,
                    number: self.numbered,
                }
            })
            .collect()
    }
}

impl LogReader for ClusterLogReader<'_> {
    type Line = FollowedLine;
    type End = ();

    fn read(&mut self, at: LogPosition) -> anyhow::Result<LogPage<FollowedLine>> {
        let found = match at {
            LogPosition::Last(lines) => self.newest(lines)?,
            LogPosition::First | LogPosition::After(_) => self.since(self.written.resume_from())?,
        };
        let unwritten = self.written.take_unwritten(found)?;
        Ok(LogPage {
            lines: self.number(unwritten),
            has_newer: false,
        })
    }

    fn end(&self) -> Option<()> {
        None
    }
}

/// The lines of a followed log that are written. A line has no id, so one is told from the
/// others by its time, level, message and labels, and equal ones are counted.
struct Written {
    /// How many equal lines are written, for those no older than where reading resumes.
    counts: HashMap<LineKey, usize>,
    /// Lines before this time are never written: the window starts there, or the newest lines
    /// a follow started with did.
    floor: DateTime<Utc>,
    newest: Option<DateTime<Utc>>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct LineKey {
    time: DateTime<Utc>,
    level: String,
    message: String,
    labels: String,
}

impl LineKey {
    fn of(line: &MetabolicLogLineResponse) -> anyhow::Result<Self> {
        let time = DateTime::parse_from_rfc3339(&line.timestamp)
            .map_err(|_| {
                anyhow::anyhow!(
                    "The Tracel Console sent a log line at '{}', which is not a time.",
                    line.timestamp
                )
            })?
            .to_utc();
        Ok(Self {
            time,
            level: line.log_level.to_string(),
            message: line.message.clone(),
            labels: line.metadata.to_string(),
        })
    }
}

impl Written {
    /// Nothing is written, and reading starts at `floor`.
    fn starting_at(floor: DateTime<Utc>) -> Self {
        Self {
            counts: HashMap::new(),
            floor,
            newest: None,
        }
    }

    /// Where the next read starts: a little before the newest line written, and never before
    /// the floor.
    fn resume_from(&self) -> DateTime<Utc> {
        self.newest
            .map_or(self.floor, |newest| self.floor.max(newest - LATENESS))
    }

    /// Lines older than the oldest of `shown`, the newest lines of the window, are left out
    /// for good.
    fn skip_before(&mut self, shown: &[MetabolicLogLineResponse]) -> anyhow::Result<()> {
        if let Some(oldest) = shown.first() {
            self.floor = LineKey::of(oldest)?.time;
        }
        Ok(())
    }

    /// The ones of `read`, oldest first, that are not written yet, now counted as written.
    fn take_unwritten(
        &mut self,
        read: Vec<MetabolicLogLineResponse>,
    ) -> anyhow::Result<Vec<MetabolicLogLineResponse>> {
        let mut read_counts: HashMap<LineKey, usize> = HashMap::new();
        let mut unwritten = Vec::new();
        for line in read {
            let key = LineKey::of(&line)?;
            let times = read_counts.entry(key.clone()).or_default();
            *times += 1;
            if *times > self.counts.get(&key).copied().unwrap_or_default() {
                unwritten.push(line);
            }
            self.newest = self.newest.max(Some(key.time));
        }
        for (key, times) in read_counts {
            let written = self.counts.entry(key).or_default();
            *written = (*written).max(times);
        }
        let resume = self.resume_from();
        self.counts.retain(|key, _| key.time >= resume);
        Ok(unwritten)
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::json;
    use tracel_client::console::metabolic::MetabolicLogLevel;

    use super::*;

    fn at(text: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(text).unwrap().to_utc()
    }

    fn line(timestamp: &str, message: &str) -> MetabolicLogLineResponse {
        MetabolicLogLineResponse {
            timestamp: timestamp.into(),
            log_level: MetabolicLogLevel::Info,
            message: message.into(),
            metadata: json!({ "node": "gpu-2" }),
        }
    }

    fn messages(lines: Vec<MetabolicLogLineResponse>) -> Vec<String> {
        lines.into_iter().map(|line| line.message).collect()
    }

    fn written_from(floor: &str) -> Written {
        Written::starting_at(at(floor))
    }

    #[test]
    fn given_lines_written_when_reading_again_from_before_them_then_only_the_new_ones_are_unwritten()
     {
        let mut written = written_from("2026-12-10T10:00:00Z");
        written
            .take_unwritten(vec![
                line("2026-12-10T10:00:01Z", "loaded"),
                line("2026-12-10T10:00:02Z", "ready"),
            ])
            .unwrap();

        let unwritten = written
            .take_unwritten(vec![
                line("2026-12-10T10:00:01Z", "loaded"),
                line("2026-12-10T10:00:02Z", "ready"),
                line("2026-12-10T10:00:03Z", "served"),
            ])
            .unwrap();

        assert_eq!(messages(unwritten), ["served"]);
    }

    #[test]
    fn given_a_line_that_arrives_late_when_reading_again_then_it_is_unwritten_though_older_than_the_newest()
     {
        let mut written = written_from("2026-12-10T10:00:00Z");
        written
            .take_unwritten(vec![line("2026-12-10T10:00:10Z", "ready")])
            .unwrap();

        let unwritten = written
            .take_unwritten(vec![
                line("2026-12-10T10:00:05Z", "loaded"),
                line("2026-12-10T10:00:10Z", "ready"),
            ])
            .unwrap();

        assert_eq!(messages(unwritten), ["loaded"]);
    }

    #[test]
    fn given_equal_lines_when_one_is_written_and_the_read_holds_two_then_the_other_is_unwritten() {
        let mut written = written_from("2026-12-10T10:00:00Z");
        written
            .take_unwritten(vec![line("2026-12-10T10:00:01Z", "retry")])
            .unwrap();

        let unwritten = written
            .take_unwritten(vec![
                line("2026-12-10T10:00:01Z", "retry"),
                line("2026-12-10T10:00:01Z", "retry"),
            ])
            .unwrap();

        assert_eq!(messages(unwritten), ["retry"]);
    }

    #[test]
    fn given_lines_that_a_follow_started_without_when_reading_again_then_reading_starts_at_the_oldest_it_showed()
     {
        let mut written = written_from("2026-12-10T09:00:00Z");
        let shown = vec![
            line("2026-12-10T10:00:01Z", "loaded"),
            line("2026-12-10T10:00:02Z", "ready"),
        ];
        written.skip_before(&shown).unwrap();
        written.take_unwritten(shown).unwrap();

        let resume = written.resume_from();

        assert_eq!(resume, at("2026-12-10T10:00:01Z"));
    }

    #[rstest]
    #[case::nothing_written(&[], "2026-12-10T09:00:00Z")]
    #[case::a_little_before_the_newest(&["2026-12-10T10:10:00Z"], "2026-12-10T10:09:30Z")]
    #[case::never_before_the_floor(&["2026-12-10T09:00:10Z"], "2026-12-10T09:00:00Z")]
    fn given_lines_written_when_asking_where_reading_resumes_then_it_is_before_the_newest_by_the_lateness_and_not_before_the_floor(
        #[case] times: &[&str],
        #[case] expected: &str,
    ) {
        let mut written = written_from("2026-12-10T09:00:00Z");
        written
            .take_unwritten(times.iter().map(|time| line(time, "x")).collect())
            .unwrap();

        let resume = written.resume_from();

        assert_eq!(resume, at(expected));
    }
}
