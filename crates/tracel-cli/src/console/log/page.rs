/// Numbered as the lines of a log are: in the order they were written, without a gap.
pub trait Numbered {
    fn number(&self) -> u64;
}

/// Lines of a log, in order.
pub struct LogPage<L> {
    pub lines: Vec<L>,
    /// Whether newer lines may already be waiting.
    pub has_newer: bool,
}
