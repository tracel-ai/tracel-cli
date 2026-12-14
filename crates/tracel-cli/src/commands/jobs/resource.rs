use tracel_client::ApiErrorCode;

use crate::console::Resource;

pub fn job(num: i32) -> Resource {
    Resource {
        code: ApiErrorCode::ComputeProviderJob,
        name: format!("job {num}"),
        plural: "jobs",
        listed_by: &["jobs", "list"],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::parse;

    #[test]
    fn given_a_job_when_its_error_says_how_to_list_them_then_tracel_has_that_command() {
        let listed = parse(job(3).listed_by);

        assert!(listed.is_ok(), "{:?}", listed.err());
    }
}
