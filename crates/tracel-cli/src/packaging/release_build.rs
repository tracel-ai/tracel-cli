//! The release build of a workspace's binaries, which cargo or a cross-build driver runs
//! with its own output kept back.

use std::io::{self, BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use anyhow::Context;
use cargo_metadata::Message;
use console::{colors_enabled_stderr, strip_ansi_codes};

use super::build_driver::BuildDriver;
use crate::workspace::{Binary, cargo_command};

/// An executable a build made.
#[derive(Debug)]
pub struct Executable {
    /// The name of the target it was built from.
    pub name: String,
    pub path: PathBuf,
}

/// How a release build ended.
pub enum BuildOutcome {
    /// It made these executables.
    Built(Vec<Executable>),
    /// It failed, with everything cargo wrote while it ran.
    Failed { output: Vec<u8> },
}

/// The release build of one binary, or of every binary.
pub struct ReleaseBuild {
    command: Command,
    label: String,
}

impl ReleaseBuild {
    /// Make the release build of `bin`, or of every binary, with `driver`, for `target` when
    /// cross-building.
    pub fn new(
        driver: BuildDriver,
        target: Option<&str>,
        linker: Option<&str>,
        bin: Option<&Binary>,
    ) -> Self {
        let mut command = cargo_command();
        command.args(driver.subcommand_args()).arg("--release");
        let mut label = format!("{} --release", driver.label());
        if let Some(bin) = bin {
            command.args(["--package", &bin.package, "--bin", &bin.name]);
            label.push_str(&format!(" --package {} --bin {}", bin.package, bin.name));
        }
        if let Some(triple) = target {
            command.args(["--target", triple]);
            label.push_str(&format!(" --target {triple}"));
            if let Some(linker) = linker {
                command
                    .arg("--config")
                    .arg(format!("target.{triple}.linker=\"{linker}\""));
            }
        }
        Self { command, label }
    }

    /// The command as messages show it.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Run the build, keeping cargo's output back. Each status line, such as
    /// `Compiling trainer v0.1.0`, goes to `status` as it comes.
    pub fn run(mut self, mut status: impl FnMut(&str)) -> anyhow::Result<BuildOutcome> {
        if colors_enabled_stderr() {
            self.command.arg("--color=always");
        }
        let mut child = self
            .command
            .arg("--message-format=json-render-diagnostics")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("Can't run `{}`", self.label))?;
        let stdout = child.stdout.take().context("Can't read cargo's output")?;
        let executables = std::thread::spawn(move || executables(BufReader::new(stdout)));

        let mut output = Vec::new();
        let mut stderr = BufReader::new(child.stderr.take().context("Can't read cargo's output")?);
        let mut line = Vec::new();
        while stderr.read_until(b'\n', &mut line)? > 0 {
            if let Some(line) = status_line(&String::from_utf8_lossy(&line)) {
                status(&line);
            }
            output.append(&mut line);
        }
        let executables = executables
            .join()
            .map_err(|_| anyhow::anyhow!("Can't read the output of `{}`.", self.label))??;
        Ok(if child.wait()?.success() {
            BuildOutcome::Built(executables)
        } else {
            BuildOutcome::Failed { output }
        })
    }
}

/// Find what cargo says it is doing in `line`, such as `Compiling trainer v0.1.0`,
/// without the path it may end with.
fn status_line(line: &str) -> Option<String> {
    const STATUSES: [&str; 6] = [
        "Blocking",
        "Compiling",
        "Downloading",
        "Downloaded",
        "Locking",
        "Updating",
    ];
    let line = strip_ansi_codes(line);
    let line = line.trim();
    let (word, _) = line.split_once(' ')?;
    if !STATUSES.contains(&word) {
        return None;
    }
    let line = match line.split_once(" (") {
        Some((line, _)) => line,
        None => line,
    };
    Some(line.to_string())
}

/// List the executables in cargo's JSON build messages.
fn executables(messages: impl BufRead) -> io::Result<Vec<Executable>> {
    let mut executables = Vec::new();
    for message in Message::parse_stream(messages) {
        let Message::CompilerArtifact(artifact) = message? else {
            continue;
        };
        if let Some(path) = artifact.executable {
            executables.push(Executable {
                name: artifact.target.name,
                path: path.into_std_path_buf(),
            });
        }
    }
    Ok(executables)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::compiling(
        "\u{1b}[1m\u{1b}[32m   Compiling\u{1b}[0m trainer v0.1.0 (/work/trainer)\n",
        "Compiling trainer v0.1.0"
    )]
    #[case::downloaded("  Downloaded serde v1.0.228\n", "Downloaded serde v1.0.228")]
    fn given_a_cargo_status_when_reading_it_then_it_says_what_cargo_does_without_paths(
        #[case] line: &str,
        #[case] expected: &str,
    ) {
        let status = status_line(line);

        assert_eq!(status.as_deref(), Some(expected));
    }

    #[rstest]
    #[case::finished("    Finished `release` profile [optimized] target(s) in 0.20s\n")]
    #[case::warning("warning: unused variable: `x`\n")]
    #[case::source_location("  --> src/main.rs:3:9\n")]
    fn given_another_cargo_line_when_reading_it_then_it_is_no_status(#[case] line: &str) {
        let status = status_line(line);

        assert_eq!(status, None);
    }

    fn trainer() -> Binary {
        Binary {
            package: "trainer".to_string(),
            name: "train".to_string(),
        }
    }

    fn args(build: &ReleaseBuild) -> Vec<&str> {
        build
            .command
            .get_args()
            .map(|arg| arg.to_str().unwrap())
            .collect()
    }

    #[test]
    fn given_a_binary_when_making_its_release_build_then_only_that_binary_is_built() {
        let build = ReleaseBuild::new(BuildDriver::Cargo, None, None, Some(&trainer()));

        assert_eq!(
            args(&build),
            [
                "build",
                "--release",
                "--package",
                "trainer",
                "--bin",
                "train"
            ]
        );
    }

    #[test]
    fn given_a_cross_target_and_its_linker_when_making_the_release_build_then_the_linker_is_set_for_that_target()
     {
        let target = "aarch64-unknown-linux-gnu";

        let build = ReleaseBuild::new(
            BuildDriver::Cargo,
            Some(target),
            Some("aarch64-linux-gnu-gcc"),
            None,
        );

        assert_eq!(
            args(&build),
            [
                "build",
                "--release",
                "--target",
                target,
                "--config",
                "target.aarch64-unknown-linux-gnu.linker=\"aarch64-linux-gnu-gcc\""
            ]
        );
    }
}
