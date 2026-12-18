use serde::Serialize;

use super::human::{counted, list_summary};

/// A list as every command returns it: `{"items": [...], "total": N}`, where `total`
/// counts the whole list, not the page `items` holds.
#[derive(Serialize)]
pub struct Listed<T> {
    pub items: Vec<T>,
    pub total: u64,
    /// The page `items` holds, for a list that comes by pages.
    #[serde(skip)]
    pub page: Option<Page>,
}

/// Which page of a list `items` holds, counting from 0, and how many a page holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page {
    pub page: u32,
    pub limit: u32,
}

impl Page {
    /// How many items come before this page.
    fn skipped(self) -> u64 {
        u64::from(self.page) * u64::from(self.limit)
    }
}

impl<T> From<Vec<T>> for Listed<T> {
    fn from(items: Vec<T>) -> Self {
        let total = items.len() as u64;
        Self {
            items,
            total,
            page: None,
        }
    }
}

impl<T> Listed<T> {
    /// The items of `page`, out of `total`.
    pub fn paged(items: Vec<T>, total: u64, page: Page) -> Self {
        Self {
            items,
            total,
            page: Some(page),
        }
    }

    /// Whether no item of the list comes after the ones this holds.
    pub fn is_last(&self) -> bool {
        let skipped = self.page.map_or(0, Page::skipped);
        self.items.is_empty() || skipped + self.items.len() as u64 >= self.total
    }

    /// What the list's summary line says: `none` for an empty list, else how many it shows
    /// out of how many, named by `forms`, singular then plural.
    pub fn tally(&self, forms: [&str; 2], none: &str) -> String {
        let skipped = self.page.map_or(0, Page::skipped);
        let shown = self.items.len() as u64;
        match (self.total, shown) {
            (0, _) => none.to_string(),
            _ if skipped == 0 => list_summary(self.items.len(), self.total, forms, none),
            (total, 0) => format!(
                "Nothing on this page: the list has {} in all.",
                counted(total, forms)
            ),
            (total, 1) => format!("Showing {} {} of {total}.", forms[0], skipped + 1),
            (total, shown) => format!(
                "Showing {} to {} of {total} {}.",
                skipped + 1,
                skipped + shown,
                forms[1]
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn listed(shown: usize, total: u64, page: Option<(u32, u32)>) -> Listed<()> {
        Listed {
            items: vec![(); shown],
            total,
            page: page.map(|(page, limit)| Page { page, limit }),
        }
    }

    #[rstest]
    #[case::a_whole_list(listed(3, 3, None), true)]
    #[case::the_first_of_several_pages(listed(50, 120, Some((0, 50))), false)]
    #[case::a_middle_page(listed(50, 120, Some((1, 50))), false)]
    #[case::the_last_page(listed(20, 120, Some((2, 50))), true)]
    #[case::a_page_that_ends_the_list_exactly(listed(50, 100, Some((1, 50))), true)]
    #[case::a_page_past_the_end(listed(0, 120, Some((9, 50))), true)]
    #[case::an_empty_list(listed(0, 0, Some((0, 50))), true)]
    fn given_a_page_when_asking_whether_it_is_the_last_then_only_one_that_reaches_the_total_is(
        #[case] page: Listed<()>,
        #[case] expected: bool,
    ) {
        let last = page.is_last();

        assert_eq!(last, expected);
    }

    #[rstest]
    #[case::nothing_at_all(listed(0, 0, None), "No experiments yet.")]
    #[case::the_whole_list(listed(3, 3, None), "3 experiments.")]
    #[case::the_first_page(listed(50, 120, Some((0, 50))), "Showing 50 of 120 experiments.")]
    #[case::a_later_page(listed(50, 120, Some((1, 50))), "Showing 51 to 100 of 120 experiments.")]
    #[case::the_last_page(listed(20, 120, Some((2, 50))), "Showing 101 to 120 of 120 experiments.")]
    #[case::a_page_of_one(listed(1, 120, Some((7, 1))), "Showing experiment 8 of 120.")]
    #[case::past_the_end(
        listed(0, 120, Some((3, 50))),
        "Nothing on this page: the list has 120 experiments in all."
    )]
    fn given_a_page_of_a_list_when_summing_it_up_then_it_says_which_items_it_shows(
        #[case] list: Listed<()>,
        #[case] expected: &str,
    ) {
        let summary = list.tally(["experiment", "experiments"], "No experiments yet.");

        assert_eq!(summary, expected);
    }
}
