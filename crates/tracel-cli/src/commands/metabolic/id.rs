//! The ids of what the Tracel Console keeps under a UUID, as the commands that take one read it.

use uuid::Uuid;

/// The id of a bench that `value` writes, as the Tracel Console writes it.
pub fn bench(value: &str) -> Result<String, String> {
    parse("bench", value).map(|id| id.to_string())
}

/// The id of a tuning that `value` writes.
pub fn tuning(value: &str) -> Result<Uuid, String> {
    parse("tuning", value)
}

/// The id `value` writes, which is a `what`'s if it is a UUID. The Tracel Console fails a route
/// whose id isn't one without saying what is wrong with it.
fn parse(what: &str, value: &str) -> Result<Uuid, String> {
    value
        .parse()
        .map_err(|_| format!("'{value}' is not the id of a {what}, which is a UUID"))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::as_the_tracel_console_writes_it(
        "3fdc6027-7740-4b82-9e80-b39caf8b3aaa",
        Ok("3fdc6027-7740-4b82-9e80-b39caf8b3aaa")
    )]
    #[case::in_capitals(
        "3FDC6027-7740-4B82-9E80-B39CAF8B3AAA",
        Ok("3fdc6027-7740-4b82-9e80-b39caf8b3aaa")
    )]
    #[case::without_dashes(
        "3fdc602777404b829e80b39caf8b3aaa",
        Ok("3fdc6027-7740-4b82-9e80-b39caf8b3aaa")
    )]
    fn given_an_id_when_reading_it_then_it_is_written_as_the_tracel_console_writes_it(
        #[case] value: &str,
        #[case] expected: Result<&str, String>,
    ) {
        let id = bench(value);

        assert_eq!(id, expected.map(String::from));
    }

    #[rstest]
    #[case::a_node_name("gpu-1")]
    #[case::too_short("3fdc6027-7740")]
    #[case::empty("")]
    fn given_something_that_is_not_an_id_when_reading_it_then_the_error_names_it_and_what_it_should_be(
        #[case] value: &str,
    ) {
        let error = tuning(value).unwrap_err();

        assert!(error.contains(&format!("'{value}'")), "{error}");
        assert!(error.contains("a tuning"), "{error}");
    }
}
