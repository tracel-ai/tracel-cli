use std::any::TypeId;

use super::Command;

/// A command that a hint or a next step suggests: its type, which says the words that run
/// it, and the arguments it is given.
pub struct Suggestion {
    command: TypeId,
    /// Arrival usage: written after the command's words, in order.
    arguments: Vec<String>,
}

impl Suggestion {
    pub fn of<C: Command>(arguments: &[&str]) -> Self {
        Self {
            command: TypeId::of::<C>(),
            arguments: arguments.iter().map(ToString::to_string).collect(),
        }
    }

    pub fn command(&self) -> TypeId {
        self.command
    }

    pub fn arguments(&self) -> &[String] {
        &self.arguments
    }
}
