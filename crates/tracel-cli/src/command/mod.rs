//! What a command of `tracel` is: a type that holds its arguments and declares its name,
//! its effect, where it works and what it returns, listed under a noun in a [`Group`].

mod confirmation;
mod definition;
mod effect;
mod group;
mod invocation;
mod ready;
mod scope;

pub use confirmation::{Confirmation, Question};
pub use definition::Command;
pub use effect::Effect;
pub use group::Group;
pub use invocation::Invocation;
pub use ready::ReadyCommand;
pub use scope::Project;
