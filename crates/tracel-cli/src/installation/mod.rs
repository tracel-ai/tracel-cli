//! The `tracel` that is running: who installed it, and what it takes to replace it with
//! another build without a moment when there is none to run.

mod installer;
mod location;
mod probe;
mod receipt;
mod swap;
mod update_lock;

pub use installer::Installer;
pub use location::Installation;
pub use probe::reported_version;
pub use receipt::Receipt;
pub use swap::{exchange_with_previous, previous_executable, replace_executable};
pub use update_lock::UpdateLock;
