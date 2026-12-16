use clap::Args;

use crate::workspace::TracelProject;

/// What `tracel` was told, with flags every command takes, about where a command works.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScopeFlags<'a> {
    /// The project `--project` names.
    pub project: Option<&'a TracelProject>,
    /// The command that links the folder to a project, written for where the command works,
    /// for the hint of a scope that finds no project.
    pub link: &'a str,
}

// The flags of a scope that has none of its own. Not a doc comment, since a derived `Args`
// takes one as the help of the command it is added to.
#[derive(Args, Debug)]
pub struct NoFlags;
