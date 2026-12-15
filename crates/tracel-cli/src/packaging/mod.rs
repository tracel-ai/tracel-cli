//! Packaging the workspace for the Tracel Console: its source as an archive, its binaries
//! built for the targets compute providers run, the digest that names a code version, and
//! the toolchains a cross build needs.

mod build_driver;
mod cross_build;
mod digest;
mod linker;
mod release_build;
mod source_package;
mod target;

pub use build_driver::{BuildDriver, choose_driver, detect_drivers, plan_cross_build};
pub use cross_build::{CrossBuild, Notice};
pub use digest::file_sha256_and_size;
pub use release_build::{BuildOutcome, Executable, ReleaseBuild};
pub use source_package::{PackageStep, package_workspace, workspace_digest};
pub use target::{
    ALL_TARGETS, Target, host_target, install_target, installed_targets, missing_targets,
    parse_target, pretty_name, resolve_targets, target_triple,
};
