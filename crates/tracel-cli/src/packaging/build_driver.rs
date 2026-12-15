//! Build-driver selection for cross-compilation.
//!
//! `tracel package` runs `cargo build`, but a cross-**OS** target needs a different
//! driver that supplies the target's toolchain: `cargo xwin build` for Windows-MSVC,
//! `cargo zigbuild` for Linux/macOS. Both proxy cargo (and forward
//! `--message-format=json`), so the rest of the build pipeline is unchanged.

use std::path::Path;
use std::process::{Command, Stdio};

use tracel_client::console::project::request::Os;

use super::cross_build::{CrossBuild, Notice};
use super::linker::resolve_linker;
use super::target::{Target, target_triple};

/// How to drive the build of a given target.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BuildDriver {
    /// `cargo build`, for the host and for another architecture of its OS.
    Cargo,
    /// `cargo zigbuild`, for Linux and macOS from another OS, with Zig as the linker.
    Zigbuild,
    /// `cargo xwin build`, for Windows MSVC from another OS.
    Xwin,
}

impl BuildDriver {
    /// The command the driver runs, as messages show it.
    pub fn label(self) -> &'static str {
        match self {
            BuildDriver::Cargo => "cargo build",
            BuildDriver::Zigbuild => "cargo zigbuild",
            BuildDriver::Xwin => "cargo xwin build",
        }
    }

    /// The arguments after `cargo` that start the build.
    pub fn subcommand_args(self) -> &'static [&'static str] {
        match self {
            BuildDriver::Cargo => &["build"],
            BuildDriver::Zigbuild => &["zigbuild"],
            BuildDriver::Xwin => &["xwin", "build"],
        }
    }
}

/// Which cross-build drivers are installed on this machine.
pub struct AvailableDrivers {
    pub zigbuild: bool,
    pub xwin: bool,
}

/// Detect installed cross-build drivers by probing their cargo-subcommand binaries.
pub fn detect_drivers() -> AvailableDrivers {
    AvailableDrivers {
        zigbuild: subcommand_installed("cargo-zigbuild"),
        xwin: subcommand_installed("cargo-xwin"),
    }
}

/// Whether `bin --version` runs.
fn subcommand_installed(bin: &str) -> bool {
    Command::new(bin)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

/// Pick the driver that builds `target` on `host`: cargo within one OS, and cargo-xwin
/// or cargo-zigbuild across, else cargo, whose build then fails to link.
pub fn choose_driver(host: Target, target: Target, avail: &AvailableDrivers) -> BuildDriver {
    if host.0 == target.0 {
        return BuildDriver::Cargo;
    }
    match target.0 {
        Os::Windows => {
            if avail.xwin {
                BuildDriver::Xwin
            } else {
                BuildDriver::Cargo
            }
        }
        Os::Linux | Os::Macos => {
            if avail.zigbuild {
                BuildDriver::Zigbuild
            } else {
                BuildDriver::Cargo
            }
        }
    }
}

/// The hint to install the cross-build tool `target` needs.
fn install_hint(target: Target) -> &'static str {
    match target.0 {
        Os::Windows => "Install it with `cargo install --locked cargo-xwin`, and LLVM.",
        Os::Linux | Os::Macos => {
            "Install it with `cargo install --locked cargo-zigbuild`, and Zig."
        }
    }
}

/// Prepare to build `target` with `driver`: the linker a cross build within one OS needs,
/// and what to tell the user the build relies on.
pub fn plan_cross_build(
    root: &Path,
    host: Target,
    target: Target,
    driver: BuildDriver,
) -> CrossBuild {
    let triple = target_triple(target.0, target.1);
    match driver {
        BuildDriver::Cargo if host.0 == target.0 => {
            // Same-OS cross-arch: a `target.<triple>.linker` setting (Linux) is enough.
            let mut build = resolve_linker(root, host, target);
            build.notices.push(Notice::Warning(format!(
                "Building {triple} with plain cargo, which may fail to link."
            )));
            build
        }
        BuildDriver::Cargo => {
            // Across operating systems without a driver, plain cargo won't link.
            noticing(Notice::Warning(format!(
                "No cross-build tool for {triple}, so it may not build.\n{}",
                install_hint(target)
            )))
        }
        BuildDriver::Zigbuild => noticing(Notice::Info(format!(
            "Building {triple} with cargo zigbuild, which needs Zig."
        ))),
        BuildDriver::Xwin => noticing(Notice::Info(format!(
            "Building {triple} with cargo xwin, which needs LLVM."
        ))),
    }
}

/// A build with no linker of its own, about which the user is told `notice`.
fn noticing(notice: Notice) -> CrossBuild {
    CrossBuild {
        linker: None,
        notices: vec![notice],
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tracel_client::console::project::request::Arch;

    use super::*;

    const LINUX_X86: Target = (Os::Linux, Arch::X86_64);
    const LINUX_ARM: Target = (Os::Linux, Arch::Arm64);
    const MAC_ARM: Target = (Os::Macos, Arch::Arm64);
    const WIN_X86: Target = (Os::Windows, Arch::X86_64);

    const ALL_DRIVERS: AvailableDrivers = AvailableDrivers {
        zigbuild: true,
        xwin: true,
    };

    #[rstest]
    #[case::same_target(LINUX_X86)]
    #[case::other_architecture(LINUX_ARM)]
    fn given_a_target_on_the_host_os_when_choosing_a_driver_then_it_is_cargo(
        #[case] target: Target,
    ) {
        let driver = choose_driver(LINUX_X86, target, &ALL_DRIVERS);

        assert_eq!(driver, BuildDriver::Cargo);
    }

    #[rstest]
    #[case::xwin_installed(true, BuildDriver::Xwin)]
    #[case::xwin_missing(false, BuildDriver::Cargo)]
    fn given_a_windows_target_when_choosing_a_driver_then_only_xwin_cross_builds(
        #[case] xwin: bool,
        #[case] expected: BuildDriver,
    ) {
        let drivers = AvailableDrivers {
            zigbuild: true,
            xwin,
        };

        let driver = choose_driver(LINUX_X86, WIN_X86, &drivers);

        assert_eq!(driver, expected);
    }

    #[rstest]
    #[case::zigbuild_installed(true, BuildDriver::Zigbuild)]
    #[case::zigbuild_missing(false, BuildDriver::Cargo)]
    fn given_a_macos_target_when_choosing_a_driver_then_zigbuild_cross_builds(
        #[case] zigbuild: bool,
        #[case] expected: BuildDriver,
    ) {
        let drivers = AvailableDrivers {
            zigbuild,
            xwin: true,
        };

        let driver = choose_driver(LINUX_X86, MAC_ARM, &drivers);

        assert_eq!(driver, expected);
    }

    #[rstest]
    #[case::zigbuild(
        BuildDriver::Zigbuild,
        MAC_ARM,
        "Building aarch64-apple-darwin with cargo zigbuild, which needs Zig."
    )]
    #[case::xwin(
        BuildDriver::Xwin,
        WIN_X86,
        "Building x86_64-pc-windows-msvc with cargo xwin, which needs LLVM."
    )]
    fn given_a_build_driver_when_planning_a_cross_build_then_the_user_is_told_what_it_needs(
        #[case] driver: BuildDriver,
        #[case] target: Target,
        #[case] message: &str,
    ) {
        let build = plan_cross_build(Path::new("."), LINUX_X86, target, driver);

        assert_eq!(
            build,
            CrossBuild {
                linker: None,
                notices: vec![Notice::Info(message.to_string())],
            }
        );
    }

    #[test]
    fn given_no_driver_for_another_os_when_planning_a_cross_build_then_the_user_is_warned_with_how_to_install_one()
     {
        let build = plan_cross_build(Path::new("."), LINUX_X86, WIN_X86, BuildDriver::Cargo);

        assert_eq!(
            build,
            CrossBuild {
                linker: None,
                notices: vec![Notice::Warning(
                    "No cross-build tool for x86_64-pc-windows-msvc, so it may not build.\nInstall it with `cargo install --locked cargo-xwin`, and LLVM."
                        .to_string()
                )],
            }
        );
    }
}
