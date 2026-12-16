use crate::ui::Layout;

/// What a command does to the Tracel Console and to this machine.
#[derive(Clone, Copy, Debug)]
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
