//! What a command of `tracel` is: a type that holds its arguments and declares its name,
//! its effect, where it works and what it returns, listed under a noun in a [`Group`].

mod any_command;
mod confirmation;
mod definition;
mod effect;
mod entry;
mod group;
mod invocation;
mod line;
mod ready;
#[cfg(test)]
mod sample;
mod scope;
mod tree;

pub use confirmation::{Confirmation, Question};
pub use definition::Command;
pub use effect::Effect;
pub use group::Group;
pub use invocation::Invocation;
pub use line::CommandLine;
pub use ready::ReadyCommand;
pub use scope::{Account, Local, Project, ProjectSelection, ScopeFlags};
pub use tree::Tree;
