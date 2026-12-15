//! Moving files to and from the Tracel Console's storage with presigned URLs, under one
//! progress bar of the bytes moved, and stopping them cleanly on Ctrl-C.

mod destination;
mod download;
mod interrupt;
mod progress;
mod upload;

pub use destination::{require_directory, require_plain_name};
pub use download::{DownloadFile, DownloadResult, download_files};
pub use upload::upload_files;
