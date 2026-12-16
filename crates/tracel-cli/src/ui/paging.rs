use clap::Args;
use serde::Serialize;

use super::listed::{Listed, Page};

/// Which page of a list to show: `--page`, counting from 0, and `--limit`, how many a page
/// holds, at most the 100 the Tracel Console gives in one page.
#[derive(Args, Clone, Copy, Debug)]
pub struct Paging {
    /// Show this page, counting from 0
    #[arg(long, value_name = "N", default_value_t = 0)]
    pub page: u32,
    /// Show this many per page, at most 100
    #[arg(long, value_name = "N", default_value_t = 50, value_parser = clap::value_parser!(u32).range(1..=100))]
    pub limit: u32,
}

impl Paging {
    /// The page it names.
    pub fn page(self) -> Page {
        Page {
            page: self.page,
            limit: self.limit,
        }
    }

    /// Cut the page it names out of `items`, the whole list, for what the Tracel Console
    /// sends in one answer rather than by pages.
    pub fn cut<T>(self, items: Vec<T>) -> Listed<T> {
        let total = items.len() as u64;
        let skipped =
            usize::try_from(u64::from(self.page) * u64::from(self.limit)).unwrap_or(usize::MAX);
        let items = items
            .into_iter()
            .skip(skipped)
            .take(self.limit as usize)
            .collect();
        Listed::paged(items, total, self.page())
    }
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

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::the_first_page(0, 2, &[1, 2])]
    #[case::a_later_page(1, 2, &[3, 4])]
    #[case::the_last_page_which_is_shorter(2, 2, &[5])]
    #[case::past_the_end(3, 2, &[])]
    #[case::far_past_the_end(u32::MAX, 100, &[])]
    fn given_a_whole_list_when_cutting_a_page_out_of_it_then_the_page_holds_its_items_and_the_whole_count(
        #[case] page: u32,
        #[case] limit: u32,
        #[case] expected: &[u32],
    ) {
        let paging = Paging { page, limit };

        let listed = paging.cut(vec![1, 2, 3, 4, 5]);

        assert_eq!(listed.items, expected);
        assert_eq!(listed.total, 5);
        assert_eq!(listed.page, Some(Page { page, limit }));
    }
}
