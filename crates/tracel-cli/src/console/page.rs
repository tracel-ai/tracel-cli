use tracel_client::console::{PageRequest, PageResponse};

use crate::error::{CliError, ErrorKind};
use crate::ui::{Listed, Page};

/// The request for `page` of a list the Tracel Console pages.
pub fn page_request(page: Page) -> PageRequest {
    PageRequest {
        page: page.page,
        limit: page.limit,
    }
}

/// The page `answer` holds, the Tracel Console's answer for `page` of a list of `plural`.
/// The Tracel Console counts every list it pages, so an answer without a count is one the CLI
/// can't list.
pub fn listed_page<T>(
    answer: PageResponse<T>,
    page: Page,
    plural: &str,
) -> Result<Listed<T>, CliError> {
    let total = answer.total.ok_or_else(|| {
        CliError::new(
            ErrorKind::Internal,
            format!("The Tracel Console sent a page of {plural} without counting them."),
        )
    })?;
    Ok(Listed::paged(answer.items, total, page))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{ErrorReport, classify};

    fn answer(total: Option<u64>) -> PageResponse<u32> {
        PageResponse {
            items: vec![4, 5],
            total,
        }
    }

    const PAGE: Page = Page { page: 1, limit: 2 };

    #[test]
    fn given_a_counted_page_when_listing_it_then_the_list_holds_its_items_and_the_count() {
        let listed = listed_page(answer(Some(7)), PAGE, "experiments").unwrap();

        assert_eq!(listed.items, [4, 5]);
        assert_eq!(listed.total, 7);
    }

    #[test]
    fn given_a_page_without_a_count_when_listing_it_then_it_is_refused_naming_the_list() {
        let refused = anyhow::Error::from(
            listed_page(answer(None), PAGE, "experiments")
                .err()
                .unwrap(),
        );

        let report = ErrorReport::new(&refused);
        assert_eq!(classify(&refused), ErrorKind::Internal);
        assert!(report.message.contains("experiments"), "{}", report.message);
    }
}
