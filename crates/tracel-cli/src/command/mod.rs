//! What a command of `tracel` is: a type that holds its arguments and declares its name,
//! its effect, where it works and what it returns, listed under a noun in a [`Group`].

mod any_command;
mod argument;
mod confirmation;
mod declaration;
mod definition;
#[cfg(test)]
mod difference;
mod effect;
mod entry;
mod group;
mod invocation;
mod line;
mod paths;
mod ready;
#[cfg(test)]
mod reference;
#[cfg(test)]
mod sample;
mod scope;
mod suggestion;
mod tree;

pub use argument::Argument;
pub use confirmation::{Confirmation, Question};
pub use declaration::Declaration;
pub use definition::Command;
#[cfg(test)]
pub use difference::Difference;
pub use effect::Effect;
pub use group::Group;
pub use invocation::Invocation;
pub use line::CommandLine;
pub use paths::Paths;
pub use ready::ReadyCommand;
#[cfg(test)]
pub use reference::Reference;
#[cfg(test)]
pub use sample::{Greet, Sing};
pub use scope::{Account, Local, Project, ProjectSelection, ScopeFlags};
pub use suggestion::Suggestion;
pub use tree::Tree;
