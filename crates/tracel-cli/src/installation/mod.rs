//! The `tracel` that is running: who installed it, and what it takes to replace it with
//! another build, keeping the one it replaces to go back to.

mod installer;
mod location;
mod managed;
mod permissions;
mod probe;
mod receipt;
mod swap;
mod update_lock;

pub use installer::Installer;
pub use location::Installation;
pub use managed::{LockedInstallation, ManagedInstallation};
pub use probe::reported_version;
pub use receipt::Receipt;
