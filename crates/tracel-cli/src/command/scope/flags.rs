use clap::Args;

use crate::tools::tracel_config::TracelProject;

/// What `tracel` was told, with flags every command takes, about where a command works.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScopeFlags<'a> {
    /// The project `--project` names.
    pub project: Option<&'a TracelProject>,
}

// The flags of a scope that has none of its own. Not a doc comment, since a derived `Args`
// takes one as the help of the command it is added to.
#[derive(Args, Debug)]
pub struct NoFlags;
