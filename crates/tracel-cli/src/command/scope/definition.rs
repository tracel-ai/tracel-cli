use std::fmt::Debug;

use clap::Args;

use super::{ScopeFlags, ScopeKind};

/// Where a command works, found on this machine without asking the Tracel Console.
pub trait Scope: Sized + 'static {
    /// The kind of place it is, as the list of the commands names it.
    const KIND: ScopeKind;

    /// The flags of its own that a command on this scope takes, beside those of every
    /// command. The command's help lists them, and no other command's does.
    type Flags: Args + Debug;

    /// Find the scope from the flags of every command, `global`, and those of its own.
    /// It runs before there is a login to ask, so what only the login knows is left to the
    /// command, in a value the scope holds until the command connects.
    fn resolve(global: &ScopeFlags<'_>, own: Self::Flags) -> anyhow::Result<Self>;

    /// The project the command's header names.
    fn project(&self) -> Option<String>;
}
