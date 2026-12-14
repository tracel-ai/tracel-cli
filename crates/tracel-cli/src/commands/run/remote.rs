use anyhow::Context;
use serde::Serialize;

use crate::command::Project;
use crate::commands::jobs::follow_queued_job;
use crate::commands::package::{Mode, PackageArgs, build_package};
use crate::console::{ProjectConsole, connect};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::helpers::{require_workspace_project, validate_project_exists_on_server};
use crate::ui::{Declined, FlowResult, Human, Outcome, Render, Terminal, Unanswered, short_digest};

/// A job `tracel run --remote` queues on a compute provider group.
pub struct RemoteRun<'a> {
    pub group: &'a str,
    /// The command the job runs the program with.
    pub command: String,
    pub packaging: PackageArgs,
    /// Queue it without asking.
    pub yes: bool,
    /// Package it and say what would be queued, without uploading or queuing anything.
    pub dry_run: bool,
    /// Follow its logs until it finishes.
    pub follow: bool,
}

/// A queued job: the data of `run --remote`, and its first NDJSON item with `--follow`.
#[derive(Serialize)]
struct QueuedJob {
    job_num: Option<i32>,
    job_id: String,
    group: String,
    digest: String,
    version_id: String,
    command: String,
    uploaded: bool,
}

impl QueuedJob {
    /// Say what was queued.
    fn summary(&self) -> String {
        let digest = short_digest(&self.digest);
        match self.job_num {
            Some(num) => format!("Queued job {num} with code version {digest}."),
            None => format!("Queued a job with code version {digest}."),
        }
    }

    /// The result of `run --remote` without `--follow`: it suggests how to watch the job,
    /// or to find it when the Tracel Console didn't send its number.
    fn into_result(self, context: &CliContext) -> FlowResult<Self> {
        let next_steps = match self.job_num.map(|num| num.to_string()) {
            Some(num) => vec![
                context.command(&["jobs", "logs", &num, "--follow"]),
                context.command(&["jobs", "wait", &num]),
            ],
            None => vec![context.command(&["jobs", "list"])],
        };
        let summary = self.summary();
        FlowResult::new(self, summary).followed_by(next_steps)
    }
}

/// The first event of `--follow`. As JSON, the queued job gains `"type": "queued"`.
#[derive(Serialize)]
#[serde(tag = "type", rename = "queued")]
struct QueuedEvent<'a> {
    #[serde(flatten)]
    job: &'a QueuedJob,
}

impl Render for QueuedEvent<'_> {
    fn render(&self, _: &mut Human<'_>) -> std::io::Result<()> {
        Ok(())
    }
}

/// The job `--dry-run` would queue.
#[derive(Serialize)]
struct DryRun {
    namespace: String,
    project: String,
    group: String,
    mode: Mode,
    digest: String,
    command: String,
}

/// Say what queueing a job on `group` needs when the user can't confirm it.
fn queueing(group: &str) -> Unanswered {
    Unanswered::new(
        format!("Queueing a job on '{group}' needs confirmation."),
        "Pass --yes to queue it without asking.",
    )
}

/// Fail before any slow work when a run on `group` needs answers the user can't give:
/// a packaging mode, or, when it `asks`, whether to queue the job.
pub fn check(
    group: &str,
    packaging: &PackageArgs,
    asks: bool,
    terminal: &Terminal,
) -> anyhow::Result<()> {
    packaging.check(terminal)?;
    if asks {
        terminal.require_confirmation(queueing(group))?;
    }
    Ok(())
}

/// Package the workspace as `tracel package` does, then queue it as a job, once the user
/// agrees.
pub fn queue(run: RemoteRun, context: &CliContext) -> anyhow::Result<Outcome> {
    let terminal = context.terminal();
    let group = run.group;
    let (project, source) = require_workspace_project(context)?;
    let linked = project.get_project();

    if run.dry_run {
        let package = build_package(context, &project, &run.packaging)?;
        terminal.info(&format!(
            "Would queue it on {group} with code version {}.",
            short_digest(&package.digest)
        ));
        let dry_run = DryRun {
            namespace: linked.namespace.clone(),
            project: linked.name.clone(),
            group: group.to_string(),
            mode: package.mode,
            digest: package.digest,
            command: run.command,
        };
        return Ok(FlowResult::new(dry_run, "Dry run: nothing was uploaded or queued.").into());
    }

    let client = connect(context)?;
    validate_project_exists_on_server(linked, &source, &client, context)?;
    let package = build_package(context, &project, &run.packaging)?;
    if !run.yes {
        let digest = short_digest(&package.digest);
        let confirmed = terminal.confirm(
            &format!("Queue it on {group} with code version {digest}?"),
            false,
            queueing(group),
        )?;
        if !confirmed {
            return Err(Declined::new("No job was queued.").into());
        }
    }

    let version = package.publish(context, &client, &project)?;
    let queued = client
        .queue_job(
            &linked.namespace,
            &linked.name,
            group,
            &version.digest,
            &run.command,
        )
        .with_context(|| format!("Can't queue a job on '{group}'"))?;
    let job = QueuedJob {
        job_num: queued.job_num,
        job_id: queued.job_id,
        group: group.to_string(),
        digest: version.digest,
        version_id: version.version_id,
        command: run.command,
        uploaded: version.uploaded,
    };
    if !run.follow {
        return Ok(job.into_result(context).into());
    }

    context.output().event(&QueuedEvent { job: &job })?;
    terminal.success(&job.summary());
    let num = job.job_num.ok_or_else(|| {
        CliError::new(
            ErrorKind::Internal,
            "The Tracel Console didn't send the job's number, so it can't be followed.",
        )
        .with_hint("Find it with `tracel jobs list`, then follow it with `tracel jobs logs <number> --follow`.")
    })?;
    let project = Project {
        namespace: linked.namespace.clone(),
        name: linked.name.clone(),
        source,
    };
    let console = ProjectConsole::new(client, project, context);
    follow_queued_job(&console, context.output(), num)?;
    Ok(Outcome::streamed().ending_on(format!("Job {num} completed.")))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::test_support::context;

    #[rstest]
    #[case::numbered(
        Some(7),
        &[
            "tracel jobs logs 7 --follow --project alice/demo",
            "tracel jobs wait 7 --project alice/demo",
        ]
    )]
    #[case::without_a_number(None, &["tracel jobs list --project alice/demo"])]
    fn given_a_queued_job_when_it_is_not_followed_then_the_next_steps_find_it_there(
        #[case] job_num: Option<i32>,
        #[case] commands: &[&str],
    ) {
        let job = QueuedJob {
            job_num,
            job_id: "5a0c".into(),
            group: "gpu".into(),
            digest: "67c31f69845e9a1e".into(),
            version_id: "9f3b".into(),
            command: "train".into(),
            uploaded: true,
        };

        let result = job.into_result(&context(&["--project", "alice/demo"]));

        assert_eq!(result.next_steps, commands);
    }
}
