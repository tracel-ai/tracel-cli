use super::{NoFlags, Scope, ScopeFlags};

/// The user's login, and what it reaches on the Tracel Console whatever the project.
pub struct Account;

impl Scope for Account {
    type Flags = NoFlags;

    fn resolve(_: &ScopeFlags<'_>, _: NoFlags) -> anyhow::Result<Self> {
        Ok(Self)
    }

    fn project(&self) -> Option<String> {
        None
    }
}
