use clap::Args;
use serde::Serialize;

/// Which page of a list to show, and the search that chooses what it holds.
#[derive(Args, Debug)]
pub struct Paging {
    /// Show this page, counting from 0
    #[arg(long, value_name = "N")]
    pub page: Option<u32>,
    /// Show this many per page
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..))]
    pub limit: Option<u32>,
    /// Show only those whose name matches this text
    #[arg(long, value_name = "TEXT")]
    pub search: Option<String>,
}

/// A page of a list and the search that chose it, to tell an empty project from a search
/// that matched nothing.
#[derive(Serialize)]
#[serde(transparent)]
pub struct SearchedPage<T> {
    pub page: T,
    #[serde(skip)]
    pub search: Option<String>,
}

/// What an empty list says: `none_yet` without a search, else that nothing matched it.
pub fn nothing_listed(search: Option<&str>, plural: &str, none_yet: &str) -> String {
    match search {
        Some(search) => format!("No {plural} match '{search}'."),
        None => none_yet.to_string(),
    }
}
