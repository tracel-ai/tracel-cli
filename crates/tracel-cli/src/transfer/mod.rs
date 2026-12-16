//! Moving files to and from the Tracel Console's storage with presigned URLs, under one
//! progress bar of the bytes moved, and stopping them cleanly on Ctrl-C, and downloading
//! the signed releases of the programs it distributes.

mod destination;
mod download;
mod interrupt;
mod progress;
mod release;
mod upload;

pub use destination::{require_directory, require_plain_name};
pub use download::{DownloadFile, DownloadResult, download_files};
#[cfg(test)]
pub use release::fixtures as release_fixtures;
pub use release::{
    Platform, Product, Release, ReleaseChannel, ReleaseConsole, Version, download_archive,
    extract_executable,
};
pub use upload::upload_files;
