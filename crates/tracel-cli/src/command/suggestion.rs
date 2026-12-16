use std::any::TypeId;

use super::Command;

/// A command that a hint or a next step suggests: its type, which says the words that run
/// it, and the arguments it is given.
pub struct Suggestion {
    command: TypeId,
    name: &'static str,
    arguments: Vec<String>,
}

impl Suggestion {
    /// Suggest `C` with `arguments`.
    pub fn of<C: Command>(arguments: &[&str]) -> Self {
        Self {
            command: TypeId::of::<C>(),
            name: C::NAME,
            arguments: arguments.iter().map(ToString::to_string).collect(),
        }
    }

    pub fn command(&self) -> TypeId {
        self.command
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn arguments(&self) -> &[String] {
        &self.arguments
    }
}
