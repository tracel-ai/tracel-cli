use crate::ui::Layout;

/// What a command does to the Tracel Console and to this machine.
#[derive(Clone, Copy, Debug)]
pub enum Effect {
    /// Changes nothing.
    Read,
}

impl Effect {
    /// How a command with this effect shows on a terminal, unless it says otherwise.
    pub fn layout(self) -> Layout {
        match self {
            Self::Read => Layout::Read,
        }
    }
}
