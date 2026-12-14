use std::collections::HashMap;

use tracel_artifact::TransferObserver;

use crate::tools::interrupt::Watch;
use crate::ui::Progress;

/// Shows on one bar the bytes every file of a transfer has moved, and cancels the transfer
/// when a signal asks it to stop.
pub struct TransferProgress {
    progress: Progress,
    moved: HashMap<String, u64>,
    watch: Watch,
}

impl TransferProgress {
    pub fn new(progress: Progress, watch: Watch) -> Self {
        Self {
            progress,
            moved: HashMap::new(),
            watch,
        }
    }

    /// The bytes `rel_path` moved, once it has.
    pub fn moved(&self, rel_path: &str) -> Option<u64> {
        self.moved.get(rel_path).copied()
    }

    /// Take the bar off the screen.
    pub fn finish(&self) {
        self.progress.clear();
    }

    fn record(&mut self, rel_path: &str, bytes: u64) {
        self.moved.insert(rel_path.to_string(), bytes);
        self.progress.set_position(self.moved.values().sum());
    }
}

impl TransferObserver for TransferProgress {
    fn file_progress(&mut self, rel_path: &str, transferred_bytes: u64) {
        self.record(rel_path, transferred_bytes);
    }

    fn file_completed(&mut self, rel_path: &str, transferred_bytes: u64) {
        self.record(rel_path, transferred_bytes);
    }

    fn is_cancelled(&self) -> bool {
        self.watch.interrupted()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::test_support::quiet_terminal;
    use crate::tools::interrupt::Interrupt;

    #[test]
    fn given_a_signal_when_asking_the_progress_then_the_transfer_is_cancelled() {
        let interrupt = Arc::new(Interrupt::default());
        let progress = TransferProgress::new(
            quiet_terminal().transfer("Uploading", 10),
            interrupt.watch(),
        );
        assert!(!progress.is_cancelled());

        interrupt.signalled();

        assert!(progress.is_cancelled());
    }
}
