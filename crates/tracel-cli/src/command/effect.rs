use std::fmt::{self, Display};

use serde::{Serialize, Serializer};

use crate::ui::Layout;

/// What a command does to the Tracel Console and to this machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Effect {
    /// Changes nothing.
    Read,
    /// Creates or changes something, on the Tracel Console or on this machine.
    Write,
    /// Spends compute the user pays for, such as queuing a job. The command asks first.
    Spend,
    /// Interrupts something that is serving, and brings it back. The command asks first
    /// when something is, and says what stops.
    Disrupt,
    /// Deletes something, or stops it for good. The command asks first.
    Destroy,
}

impl Effect {
    /// How a command with this effect shows on a terminal, unless it says otherwise.
    /// `about` is its help.
    pub fn layout(self, about: &str) -> Layout {
        match self {
            Self::Read => Layout::Read,
            Self::Write | Self::Spend | Self::Disrupt | Self::Destroy => Layout::flow(about),
        }
    }
}

#[cfg(test)]
impl Effect {
    /// What a command with this effect does, for the reader of the commands' reference.
    pub fn meaning(self) -> &'static str {
        match self {
            Self::Read => "Changes nothing.",
            Self::Write => "Creates or changes something on the Tracel Console or on this machine.",
            Self::Spend => "Spends compute you pay for, such as queuing a job, and asks first.",
            Self::Disrupt => {
                "Interrupts something that is serving and brings it back, asking first when something is."
            }
            Self::Destroy => "Deletes something or stops it for good, and asks first.",
        }
    }
}

impl Display for Effect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Read => "read",
            Self::Write => "write",
            Self::Spend => "spend",
            Self::Disrupt => "disrupt",
            Self::Destroy => "destroy",
        })
    }
}

impl Serialize for Effect {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}
