//! A job for the tests of several modules.

use tracel_client::console::job::response::{JobProjectResponse, JobResponse, JobStatus};

/// Job 14, which ran for 1 min 5 s, with `status`.
pub fn job(status: JobStatus) -> JobResponse {
    JobResponse {
        job_num: 14,
        compute_provider_id: None,
        job_project: JobProjectResponse {
            project_name: "demo".into(),
            namespace_name: "test".into(),
        },
        job_project_version: "67c31f69845e9a1e".into(),
        job_command: "train".into(),
        status,
        status_message: String::new(),
        execution_context: None,
        created_at: "2026-10-13T15:00:00Z".into(),
        started_at: Some("2026-10-13T15:02:00Z".into()),
        completed_at: Some("2026-10-13T15:03:05Z".into()),
    }
}
