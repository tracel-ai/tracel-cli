//! Building a workspace binary while the terminal shows what cargo compiles.

use std::io::{self, Write};
use std::path::PathBuf;

use anyhow::Context;

use crate::packaging::{BuildOutcome, Executable, ReleaseBuild};
use crate::ui::Terminal;
use crate::workspace::Binary;

/// Run `build` under a spinner saying `building` and what cargo compiles, and list the
/// executables it made. The spinner clears once the build is done; cargo's own output
/// shows only when the build fails.
pub fn build_executables(
    terminal: &Terminal,
    build: ReleaseBuild,
    building: &str,
) -> anyhow::Result<Vec<Executable>> {
    let label = build.label().to_string();
    let spinner = terminal.spinner(building);
    let outcome = build.run(|status| {
        spinner.set_message(format!("{building}: {status}"));
    });
    spinner.clear();
    match outcome? {
        BuildOutcome::Built(executables) => Ok(executables),
        BuildOutcome::Failed { output } => {
            let _ = io::stderr().write_all(&output);
            anyhow::bail!("`{label}` failed.")
        }
    }
}

/// Run `build` as [`build_executables`] does, and return the path of the executable of
/// `binary`.
pub fn build_binary(
    terminal: &Terminal,
    build: ReleaseBuild,
    building: &str,
    binary: &Binary,
) -> anyhow::Result<PathBuf> {
    let label = build.label().to_string();
    build_executables(terminal, build, building)?
        .into_iter()
        .find(|executable| executable.name == binary.name)
        .map(|executable| executable.path)
        .with_context(|| format!("`{label}` made no binary '{}'", binary.name))
}
