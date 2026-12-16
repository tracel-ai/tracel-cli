use tracel_client::ApiErrorCode;

use super::list::ListJobs;
use crate::command::Suggestion;
use crate::console::Resource;

pub fn job(num: i32) -> Resource {
    Resource {
        codes: vec![ApiErrorCode::ComputeProviderJob],
        name: format!("job {num}"),
        plural: "jobs",
        listed_by: Suggestion::of::<ListJobs>(&[]),
        within: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::missing_hint;

    #[test]
    fn given_a_missing_job_when_saying_how_to_find_one_then_it_names_the_list_of_jobs() {
        let hint = missing_hint(&job(3));

        assert_eq!(
            hint,
            "List jobs with `tracel jobs list --project alice/demo`."
        );
    }
}
