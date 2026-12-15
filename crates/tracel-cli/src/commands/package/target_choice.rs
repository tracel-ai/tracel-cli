//! Choosing the targets to build for, and installing the ones rustup lacks.

use std::collections::HashSet;

use crate::packaging::{
    ALL_TARGETS, Target, install_target, pretty_name, resolve_targets, target_triple,
};
use crate::ui::{Declined, Terminal, Unanswered};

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

/// Install the `missing` targets with rustup when `install_targets` says so or the user
/// agrees.
pub fn install_missing_targets(
    terminal: &Terminal,
    missing: &[&str],
    install_targets: bool,
) -> anyhow::Result<()> {
    if missing.is_empty() {
        return Ok(());
    }
    let list = missing.join(", ");
    if !install_targets
        && !terminal.confirm(
            &format!("Install {list} with rustup?"),
            true,
            Unanswered::new(
                format!("Installing {list} needs confirmation."),
                "Pass --install-targets to install them without asking.",
            ),
        )?
    {
        return Err(Declined::new("Nothing was packaged.").into());
    }
    missing.iter().try_for_each(|triple| install_target(triple))
}
