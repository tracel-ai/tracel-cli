use clap::{Args, ValueEnum};
use serde::Serialize;

use crate::error::{CliError, ErrorKind};
use crate::packaging::parse_target;
use crate::ui::{Terminal, Unanswered};

/// How the workspace is packaged, as `package` and `run --remote` take it.
#[derive(Args, Clone, Debug)]
pub struct Packaging {
    /// Package a compiled binary or the source
    #[arg(long, value_enum)]
    pub mode: Option<Mode>,
    /// Build for this target triple; repeat for more
    #[arg(long = "target", value_name = "TRIPLE")]
    pub targets: Vec<String>,
    /// Binary to build, when there are several
    #[arg(long, value_name = "NAME")]
    pub bin: Option<String>,
    /// Install missing Rust targets without asking
    #[arg(long)]
    pub install_targets: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Binary,
    Source,
}

const MODE_NEEDED: &str = "Packaging needs a mode.";
const MODE_HINT: &str = "Pass --mode binary or --mode source.";

impl Packaging {
    /// Reject flags that can't work before doing anything: a missing `--mode` without
    /// prompts, an unknown `--target`, or `--target` with `--mode source`.
    pub fn check(&self, terminal: &Terminal) -> anyhow::Result<()> {
        if self.mode.is_none() && !terminal.is_interactive() {
            return Err(CliError::new(ErrorKind::Usage, MODE_NEEDED)
                .with_hint(MODE_HINT)
                .into());
        }
        if let Some(mode) = self.mode {
            check_targets_allowed(mode, &self.targets)?;
        }
        for triple in &self.targets {
            parse_target(triple)?;
        }
        Ok(())
    }

    /// The mode `--mode` names, else the one the user picks, when the targets go with it.
    pub fn choose_mode(&self, terminal: &Terminal) -> anyhow::Result<Mode> {
        let mode = match self.mode {
            Some(mode) => mode,
            None => terminal.select(
                "Mode",
                &[
                    (
                        Mode::Binary,
                        "Binary (more secure)",
                        "ship a compiled binary; your source is not uploaded",
                    ),
                    (
                        Mode::Source,
                        "Source (more portable)",
                        "upload source; it is built on the compute provider",
                    ),
                ],
                None,
                Unanswered::new(MODE_NEEDED, MODE_HINT),
            )?,
        };
        check_targets_allowed(mode, &self.targets)?;
        Ok(mode)
    }
}

fn check_targets_allowed(mode: Mode, targets: &[String]) -> Result<(), CliError> {
    if mode == Mode::Source && !targets.is_empty() {
        return Err(CliError::new(
            ErrorKind::Usage,
            "--target is only valid with --mode binary.",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::error::{ErrorReport, classify};
    use crate::test_support::failure;

    use super::*;

    #[test]
    fn given_no_mode_and_no_terminal_when_packaging_then_it_asks_for_a_mode() {
        let error = failure(&["package"]);

        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::Usage);
        assert_eq!(report.message, MODE_NEEDED);
        assert_eq!(report.hint, Some(MODE_HINT));
    }

    #[test]
    fn given_targets_with_the_source_mode_when_packaging_then_they_are_refused() {
        let error = failure(&[
            "package",
            "--mode",
            "source",
            "--target",
            "x86_64-unknown-linux-gnu",
        ]);

        assert_eq!(classify(&error), ErrorKind::Usage);
        assert_eq!(
            ErrorReport::new(&error).message,
            "--target is only valid with --mode binary."
        );
    }
}
