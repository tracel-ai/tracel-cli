use std::any::TypeId;
use std::collections::HashMap;

use super::Suggestion;

/// The words that run each command of a tree, such as `jobs logs`, found by the command's
/// type.
#[derive(Default)]
pub struct Paths {
    words: HashMap<TypeId, Vec<&'static str>>,
}

impl FromIterator<(TypeId, Vec<&'static str>)> for Paths {
    fn from_iter<I: IntoIterator<Item = (TypeId, Vec<&'static str>)>>(paths: I) -> Self {
        Self {
            words: paths.into_iter().collect(),
        }
    }
}

impl Paths {
    /// The words that run `suggestion`, then its arguments. A command the tree doesn't list
    /// has only its name.
    pub fn words<'a>(&'a self, suggestion: &'a Suggestion) -> Vec<&'a str> {
        let path = self
            .words
            .get(&suggestion.command())
            .map_or_else(|| vec![suggestion.name()], Clone::clone);
        path.into_iter()
            .chain(suggestion.arguments().iter().map(String::as_str))
            .collect()
    }
}
