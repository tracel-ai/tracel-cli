//! The targets packaging builds for: an operating system and an architecture, with the names
//! the Tracel Console, rustup and people know them by.

use std::collections::HashSet;
use std::process::{Command, Stdio};

use anyhow::Context;
use tracel_client::console::project::request::{Arch, Os};

use crate::error::{CliError, ErrorKind};

/// An operating system and an architecture a binary is built for.
pub type Target = (Os, Arch);

/// The targets packaging builds for, in display order. macOS on Intel isn't one.
pub const ALL_TARGETS: [Target; 5] = [
    (Os::Linux, Arch::X86_64),
    (Os::Linux, Arch::Arm64),
    (Os::Macos, Arch::Arm64),
    (Os::Windows, Arch::X86_64),
    (Os::Windows, Arch::Arm64),
];

/// Canonical Rust target triple for an (os, arch) pair. Must match the server's
/// `TargetTriplet::Display`, because the upload-URL map is keyed by this string.
pub fn target_triple(os: Os, arch: Arch) -> &'static str {
    match (os, arch) {
        (Os::Windows, Arch::X86_64) => "x86_64-pc-windows-msvc",
        (Os::Windows, Arch::Arm64) => "aarch64-pc-windows-msvc",
        (Os::Linux, Arch::X86_64) => "x86_64-unknown-linux-gnu",
        (Os::Linux, Arch::Arm64) => "aarch64-unknown-linux-gnu",
        (Os::Macos, Arch::X86_64) => "x86_64-apple-darwin",
        (Os::Macos, Arch::Arm64) => "aarch64-apple-darwin",
    }
}

/// Read a `--target` triple.
pub fn parse_target(triple: &str) -> Result<Target, CliError> {
    ALL_TARGETS
        .iter()
        .copied()
        .find(|&(os, arch)| target_triple(os, arch) == triple)
        .ok_or_else(|| {
            let valid = ALL_TARGETS
                .iter()
                .map(|&(os, arch)| target_triple(os, arch))
                .collect::<Vec<_>>()
                .join(", ");
            CliError::new(
                ErrorKind::Usage,
                format!("No target '{triple}'. Targets: {valid}."),
            )
        })
}

/// The targets the `--target` triples in `requested` name, once each, in request order,
/// or `host` when there are none.
pub fn resolve_targets(host: Target, requested: &[String]) -> Result<Vec<Target>, CliError> {
    if requested.is_empty() {
        return Ok(vec![host]);
    }
    let mut targets = Vec::new();
    for triple in requested {
        let target = parse_target(triple)?;
        if !targets.contains(&target) {
            targets.push(target);
        }
    }
    Ok(targets)
}

/// Name an (os, arch) pair for people, such as "Linux x86_64".
pub fn pretty_name(os: Os, arch: Arch) -> &'static str {
    match (os, arch) {
        (Os::Linux, Arch::X86_64) => "Linux x86_64",
        (Os::Linux, Arch::Arm64) => "Linux arm64",
        (Os::Macos, Arch::X86_64) => "macOS x86_64",
        (Os::Macos, Arch::Arm64) => "macOS arm64",
        (Os::Windows, Arch::X86_64) => "Windows x86_64",
        (Os::Windows, Arch::Arm64) => "Windows arm64",
    }
}

/// Detect the host OS/arch
pub fn host_target() -> anyhow::Result<Target> {
    let os = match std::env::consts::OS {
        "windows" => Os::Windows,
        "linux" => Os::Linux,
        "macos" => Os::Macos,
        other => anyhow::bail!("Packaging doesn't support this operating system ({other})."),
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => Arch::X86_64,
        "aarch64" | "arm64" => Arch::Arm64,
        other => anyhow::bail!("Packaging doesn't support this architecture ({other})."),
    };
    if (os, arch) == (Os::Macos, Arch::X86_64) {
        anyhow::bail!("Packaging doesn't support macOS on Intel.");
    }
    Ok((os, arch))
}

/// List the targets `rustup target list --installed` reports, none when rustup fails,
/// so that every cross target then counts as missing.
pub fn installed_targets() -> HashSet<String> {
    let output = Command::new("rustup")
        .arg("target")
        .arg("list")
        .arg("--installed")
        .stderr(Stdio::null())
        .output();

    match output {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|line| line.trim().to_string())
            .filter(|line| !line.is_empty())
            .collect(),
        _ => HashSet::new(),
    }
}

/// The triples of the `selected` targets other than `host` that `installed` doesn't list.
pub fn missing_targets(
    selected: &[Target],
    host: Target,
    installed: &HashSet<String>,
) -> Vec<&'static str> {
    selected
        .iter()
        .filter(|&&target| target != host)
        .map(|&(os, arch)| target_triple(os, arch))
        .filter(|triple| !installed.contains(*triple))
        .collect()
}

/// Install a target's standard library with `rustup target add`, showing its output
/// on stderr.
pub fn install_target(triple: &str) -> anyhow::Result<()> {
    let status = Command::new("rustup")
        .arg("target")
        .arg("add")
        .arg(triple)
        .stdin(Stdio::null())
        .stdout(Stdio::from(std::io::stderr()))
        .status()
        .with_context(|| format!("Can't run `rustup target add {triple}`"))?;
    if !status.success() {
        anyhow::bail!("`rustup target add {triple}` failed.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINUX_X86: Target = (Os::Linux, Arch::X86_64);
    const LINUX_ARM: Target = (Os::Linux, Arch::Arm64);
    const WINDOWS_X86: Target = (Os::Windows, Arch::X86_64);

    #[test]
    fn given_no_requested_target_when_resolving_targets_then_it_is_the_host() {
        let targets = resolve_targets((Os::Macos, Arch::Arm64), &[]).unwrap();

        assert_eq!(targets, [(Os::Macos, Arch::Arm64)]);
    }

    #[test]
    fn given_a_target_requested_twice_when_resolving_targets_then_it_appears_once_in_request_order()
    {
        let requested = [
            "aarch64-unknown-linux-gnu".to_string(),
            "x86_64-pc-windows-msvc".to_string(),
            "aarch64-unknown-linux-gnu".to_string(),
        ];

        let targets = resolve_targets(LINUX_X86, &requested).unwrap();

        assert_eq!(targets, [LINUX_ARM, WINDOWS_X86]);
    }

    #[test]
    fn given_an_unknown_triple_when_parsing_a_target_then_the_error_lists_the_targets() {
        let error = parse_target("x86_64-apple-darwin").unwrap_err();

        let message = error.to_string();
        assert_eq!(error.kind, ErrorKind::Usage);
        for target in [
            "x86_64-unknown-linux-gnu",
            "aarch64-unknown-linux-gnu",
            "aarch64-apple-darwin",
            "x86_64-pc-windows-msvc",
            "aarch64-pc-windows-msvc",
        ] {
            assert!(message.contains(target), "{message}");
        }
    }

    #[test]
    fn given_selected_targets_when_listing_the_missing_ones_then_the_host_and_installed_targets_are_left_out()
     {
        let installed = HashSet::from(["aarch64-unknown-linux-gnu".to_string()]);

        let missing = missing_targets(&[LINUX_X86, LINUX_ARM, WINDOWS_X86], LINUX_X86, &installed);

        assert_eq!(missing, ["x86_64-pc-windows-msvc"]);
    }
}
