//! Choosing the targets to build for, and installing the ones rustup lacks.

use std::collections::HashSet;

use crate::error::{CliError, ErrorKind};
use crate::packaging::{
    ALL_TARGETS, Target, install_target, pretty_name, resolve_targets, target_triple,
};
use crate::ui::{Terminal, Unanswered};

/// Choose the targets: those `--target` names, else the host when the user can't answer,
/// else the user's choice.
pub fn select_targets(
    terminal: &Terminal,
    requested: &[String],
    host: Target,
    installed: &HashSet<String>,
) -> anyhow::Result<Vec<Target>> {
    if !requested.is_empty() || !terminal.is_interactive() {
        return resolve_targets(host, requested).map_err(anyhow::Error::from);
    }
    prompt_targets(terminal, host, installed)
}

/// Ask which targets to build, the host first. Targets rustup hasn't installed are
/// dimmed.
fn prompt_targets(
    terminal: &Terminal,
    host: Target,
    installed: &HashSet<String>,
) -> anyhow::Result<Vec<Target>> {
    // Host first, then the remaining targets in canonical order.
    let mut ordered: Vec<Target> = vec![host];
    ordered.extend(ALL_TARGETS.iter().copied().filter(|t| *t != host));

    let items: Vec<(Target, String, String)> = ordered
        .iter()
        .map(|&(os, arch)| {
            let triple = target_triple(os, arch);
            let name = pretty_name(os, arch);

            if (os, arch) == host {
                (
                    (os, arch),
                    format!("{name}  ({triple})  (this machine)"),
                    "builds natively".to_string(),
                )
            } else if installed.contains(triple) {
                ((os, arch), format!("{name}  ({triple})"), String::new())
            } else {
                // Dim the whole label, which stays dim under the cursor, and keep a
                // marker that survives without colors.
                (
                    (os, arch),
                    console::style(format!("{name}  ({triple})  not installed"))
                        .dim()
                        .to_string(),
                    "installed with rustup if chosen".to_string(),
                )
            }
        })
        .collect();

    terminal.multiselect(
        "Targets",
        &items,
        vec![host],
        Unanswered::new("Packaging needs targets.", "Pass --target <triple>."),
    )
}

/// Install the `missing` targets with rustup when `install_targets` says so, and otherwise
/// fail naming them and the flag.
pub fn install_missing_targets(missing: &[&str], install_targets: bool) -> anyhow::Result<()> {
    if missing.is_empty() {
        return Ok(());
    }
    if !install_targets {
        return Err(targets_missing(missing).into());
    }
    missing.iter().try_for_each(|triple| install_target(triple))
}

/// The error for Rust targets that aren't installed.
fn targets_missing(missing: &[&str]) -> CliError {
    let list = missing.join(", ");
    let (message, them) = match missing {
        [_] => (format!("The Rust target {list} isn't installed."), "it"),
        _ => (format!("The Rust targets {list} aren't installed."), "them"),
    };
    CliError::new(ErrorKind::Usage, message).with_hint(format!(
        "Pass --install-targets to install {them} with rustup."
    ))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::error::{ErrorReport, classify};

    #[rstest]
    #[case::one(&["wasm32-unknown-unknown"], "target wasm32-unknown-unknown isn't")]
    #[case::several(&["a-b-c", "d-e-f"], "targets a-b-c, d-e-f aren't")]
    fn given_missing_targets_and_no_flag_when_installing_them_then_it_fails_naming_them_and_the_flag(
        #[case] missing: &[&str],
        #[case] named: &str,
    ) {
        let error = install_missing_targets(missing, false).unwrap_err();

        let report = ErrorReport::new(&error);
        assert_eq!(classify(&error), ErrorKind::Usage);
        assert!(report.message.contains(named), "{}", report.message);
        assert!(report.hint.unwrap().contains("--install-targets"));
    }
}
