use super::{NoFlags, Scope, ScopeFlags, ScopeKind};

/// This machine: the folder the command runs in, and what it keeps there. The command
/// finds what it works on itself.
pub struct Local;

impl Scope for Local {
    const KIND: ScopeKind = ScopeKind::Local;

    type Flags = NoFlags;

    fn resolve(_: &ScopeFlags<'_>, _: NoFlags) -> anyhow::Result<Self> {
        Ok(Self)
    }

    fn project(&self) -> Option<String> {
        None
    }
}
