use tracel_client::console::experiment::response::ExperimentStatus;

/// Name an experiment status in a word: "stopping" for the server's `cancel_requested`.
pub fn status_name(status: &ExperimentStatus) -> String {
    match status {
        ExperimentStatus::CancelRequested => "stopping".into(),
        status => status.to_string(),
    }
}
