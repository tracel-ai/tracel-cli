use crate::ui::Layout;

/// What a command does to the Tracel Console and to this machine.
#[derive(Clone, Copy, Debug)]
pub enum Effect {
    /// Changes nothing.
    Read,
    /// Creates or changes something, on the Tracel Console or on this machine.
    Write,
    /// Deletes something, or stops it for good. The command asks first.
    Destroy,
}

impl Effect {
    /// How a command with this effect shows on a terminal, unless it says otherwise.
    /// `about` is its help.
    pub fn layout(self, about: &str) -> Layout {
        match self {
            Self::Read => Layout::Read,
            Self::Write | Self::Destroy => Layout::flow(about),
        }
    }
}
