use anyhow::Context;
use serde::Serialize;

use crate::command::{Project, ProjectSelection};
use crate::commands::jobs::follow_queued_job;
use crate::commands::package::{Mode, Packaging, build_package};
use crate::console::{ProjectConsole, connect};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::helpers::validate_project_exists_on_server;
use crate::tools::workspace::WorkspaceInfo;
use crate::ui::{Declined, FlowResult, Human, Outcome, Render, Terminal, Unanswered, short_digest};

/// A job `tracel run --remote` queues on a compute provider group.
pub struct RemoteRun<'a> {
    pub group: &'a str,
    /// The command the job runs the program with.
    pub command: String,
    pub packaging: Packaging,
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
    packaging: &Packaging,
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
/// agrees. It needs the project the workspace is packaged for.
pub fn queue(
    run: RemoteRun,
    workspace: &WorkspaceInfo,
    selection: &ProjectSelection,
    context: &CliContext,
) -> anyhow::Result<Outcome> {
    let project = selection.required()?;
    if run.dry_run {
        return dry_run(run, workspace, project, context);
    }

    let terminal = context.terminal();
    let group = run.group;
    let client = connect(context)?;
    validate_project_exists_on_server(&project, &client, context)?;
    let package = build_package(context, workspace, &run.packaging)?;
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
            &project.namespace,
            &project.name,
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
    let num = job.job_num.ok_or_else(|| unnumbered(context))?;
    let console = ProjectConsole::new(client, project, context);
    follow_queued_job(&console, context.output(), num)?;
    Ok(Outcome::streamed().ending_on(format!("Job {num} completed.")))
}

/// Package the workspace and say what would be queued, without logging in, uploading or
/// queuing anything.
fn dry_run(
    run: RemoteRun,
    workspace: &WorkspaceInfo,
    project: Project,
    context: &CliContext,
) -> anyhow::Result<Outcome> {
    let package = build_package(context, workspace, &run.packaging)?;
    context.terminal().info(&format!(
        "Would queue it on {} with code version {}.",
        run.group,
        short_digest(&package.digest)
    ));
    let dry_run = DryRun {
        namespace: project.namespace,
        project: project.name,
        group: run.group.to_string(),
        mode: package.mode,
        digest: package.digest,
        command: run.command,
    };
    Ok(FlowResult::new(dry_run, "Dry run: nothing was uploaded or queued.").into())
}

/// The error for a queued job that the Tracel Console gave no number, so it can't be
/// followed.
fn unnumbered(context: &CliContext) -> CliError {
    CliError::new(
        ErrorKind::Internal,
        "The Tracel Console didn't send the job's number, so it can't be followed.",
    )
    .with_hint(format!(
        "Find it with `{}`, then follow it with `{} <number> --follow`.",
        context.command(&["jobs", "list"]),
        context.command(&["jobs", "logs"]),
    ))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::ErrorReport;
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

    #[test]
    fn given_a_queued_job_without_a_number_when_following_it_then_the_hint_finds_it_in_the_project()
    {
        let context = context(&["--project", "alice/demo"]);
        let error = anyhow::Error::new(unnumbered(&context));

        let report = ErrorReport::new(&error);

        assert_eq!(
            report.hint,
            Some(
                "Find it with `tracel jobs list --project alice/demo`, then follow it with `tracel jobs logs --project alice/demo <number> --follow`."
            )
        );
    }
}
