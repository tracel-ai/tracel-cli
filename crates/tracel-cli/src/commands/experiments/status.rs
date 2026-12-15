/// Name an experiment status in a word: "stopping" for the server's `cancel_requested`.
pub fn status_name(status: &str) -> &str {
    match status {
        "cancel_requested" => "stopping",
        status => status,
    }
}
