use serde::Serialize;

use crate::installation::Installer;
use crate::transfer::{ReleaseChannel, Version};

/// What `tracel update` found or did, the same for every form of it.
#[derive(Serialize)]
pub struct Updated {
    /// The version that ran the command.
    pub from: Version,
    /// The version tracel is on once the command is done, or would be on with a dry run.
    pub to: Version,
    pub release_channel: ReleaseChannel,
    /// Whether the executable was replaced.
    pub updated: bool,
    /// What installed this tracel.
    pub managed_by: Installer,
}
