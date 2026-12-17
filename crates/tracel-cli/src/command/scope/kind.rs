use std::fmt::{self, Display};

use serde::{Serialize, Serializer};

/// The kinds of place a command works, as a list of the commands names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScopeKind {
    /// [`Local`](super::Local): this machine.
    Local,
    /// [`Account`](super::Account): the user's login.
    Account,
    /// [`Project`](super::Project): the project that something selects.
    Project,
    /// [`ProjectSelection`](super::ProjectSelection): a project, when the command needs one.
    ProjectSelection,
}

impl Display for ScopeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Local => "local",
            Self::Account => "account",
            Self::Project => "project",
            Self::ProjectSelection => "optional_project",
        })
    }
}

impl Serialize for ScopeKind {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}
