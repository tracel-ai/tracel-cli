use std::any::TypeId;
use std::collections::HashMap;

use super::Suggestion;

/// The words that run each command of a tree, such as `jobs logs`.
pub struct Paths {
    /// Keyed usage: a command's words by its type.
    pub by_command: HashMap<TypeId, Vec<&'static str>>,
}

impl FromIterator<(TypeId, Vec<&'static str>)> for Paths {
    fn from_iter<I: IntoIterator<Item = (TypeId, Vec<&'static str>)>>(paths: I) -> Self {
        Self {
            by_command: paths.into_iter().collect(),
        }
    }
}

impl Paths {
    /// The words that run `suggestion`, then its arguments.
    ///
    /// # Assumptions
    /// The tree lists the suggested command.
    pub fn words<'a>(&'a self, suggestion: &'a Suggestion) -> Vec<&'a str> {
        let path = self
            .by_command
            .get(&suggestion.command())
            .expect("the tree lists every suggested command");
        path.iter()
            .copied()
            .chain(suggestion.arguments().iter().map(String::as_str))
            .collect()
    }
}
