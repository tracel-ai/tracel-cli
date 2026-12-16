//! The releases of a program the Tracel Console distributes: asking it for the one a release
//! channel or a version names, downloading its archive, and trusting nothing from it until
//! the archive is the one announced and, for a signed product, signed for that release.

mod announced;
mod archive;
mod channel;
mod console;
mod download;
#[cfg(test)]
pub mod fixtures;
mod platform;
mod product;
mod version;

pub use announced::Release;
pub use archive::extract_executable;
pub use channel::ReleaseChannel;
pub use console::ReleaseConsole;
pub use download::download_archive;
pub use platform::Platform;
pub use product::Product;
pub use version::Version;
