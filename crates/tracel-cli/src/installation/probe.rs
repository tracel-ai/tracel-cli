use std::io::{self, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::error::{CliError, ErrorKind};
use crate::transfer::Version;

const ANSWER_WITHIN: Duration = Duration::from_secs(10);
const POLL_EVERY: Duration = Duration::from_millis(20);
const BUSY_FOR_AT_MOST: Duration = Duration::from_secs(2);

/// The version `executable` says it is when run with `--version`, such as `0.9.0` for
/// `tracel 0.9.0`.
pub fn reported_version(executable: &Path) -> anyhow::Result<Version> {
    reported_version_within(executable, ANSWER_WITHIN)
}

fn reported_version_within(executable: &Path, within: Duration) -> anyhow::Result<Version> {
    let refusal = |reason: String| {
        CliError::new(
            ErrorKind::Internal,
            format!("'{}' {reason}.", executable.display()),
        )
    };
    let mut command = Command::new(executable);
    command
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = spawn_once_closed(&mut command)
        .map_err(|error| refusal(format!("doesn't run: {error}")))?;
    let succeeded = finished_within(&mut child, within)
        .ok_or_else(|| refusal("doesn't answer `--version`".to_string()))?;
    let mut said = String::new();
    if let Some(mut stdout) = child.stdout.take() {
        let _ = stdout.read_to_string(&mut said);
    }
    match succeeded {
        true => said
            .split_whitespace()
            .last()
            .and_then(|version| version.parse().ok())
            .ok_or_else(|| refusal("doesn't say which version it is".to_string()).into()),
        false => Err(refusal("fails when asked for its version".to_string()).into()),
    }
}

/// Spawn a program that was just written. A process forked while it was open holds it open
/// for writing until it execs, and the system refuses to run it for that long.
fn spawn_once_closed(command: &mut Command) -> io::Result<Child> {
    let deadline = Instant::now() + BUSY_FOR_AT_MOST;
    loop {
        match command.spawn() {
            Err(error)
                if error.kind() == io::ErrorKind::ExecutableFileBusy
                    && Instant::now() < deadline =>
            {
                thread::sleep(POLL_EVERY)
            }
            spawned => return spawned,
        }
    }
}

/// Whether the child succeeded, once it has finished, or `None` after `within`, when it is
/// killed.
fn finished_within(child: &mut Child, within: Duration) -> Option<bool> {
    let deadline = Instant::now() + within;
    while Instant::now() < deadline {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status.success());
        }
        thread::sleep(POLL_EVERY);
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use rstest::rstest;

    use super::*;

    fn program(script: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("tracel");
        fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        (directory, path)
    }

    #[test]
    fn given_a_program_that_names_its_version_when_asking_it_then_the_version_is_read() {
        let (_directory, path) = program(r#"echo "tracel 0.9.0""#);

        let version = reported_version(&path).unwrap();

        assert_eq!(version.to_string(), "0.9.0");
    }

    #[test]
    fn given_a_program_still_open_for_writing_when_asking_it_then_it_is_asked_once_closed() {
        let (_directory, path) = program(r#"echo "tracel 0.9.0""#);
        let writing = fs::OpenOptions::new().append(true).open(&path).unwrap();
        let closing = thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            drop(writing);
        });

        let version = reported_version(&path).unwrap();

        closing.join().unwrap();
        assert_eq!(version.to_string(), "0.9.0");
    }

    #[rstest]
    #[case::no_version(r#"echo "hello""#)]
    #[case::nothing("true")]
    #[case::failure(r#"echo "tracel 0.9.0"; exit 3"#)]
    fn given_a_program_that_does_not_answer_properly_when_asking_it_then_it_is_refused(
        #[case] script: &str,
    ) {
        let (_directory, path) = program(script);

        let error = reported_version(&path).unwrap_err();

        assert!(error.to_string().contains("tracel"), "{error}");
    }

    #[test]
    fn given_a_program_that_never_answers_when_asking_it_then_it_is_stopped() {
        let (_directory, path) = program("sleep 30");

        let error = reported_version_within(&path, Duration::from_millis(200)).unwrap_err();

        assert!(error.to_string().contains("doesn't answer"), "{error}");
    }

    #[test]
    fn given_a_file_that_is_not_a_program_when_asking_it_then_it_is_refused() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("tracel");
        fs::write(&path, "not a program").unwrap();

        let error = reported_version(&path).unwrap_err();

        assert!(error.to_string().contains("doesn't run"), "{error}");
    }
}
