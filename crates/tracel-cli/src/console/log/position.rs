/// Where a page of a log is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogPosition {
    /// At its last lines, at most this many.
    Last(u32),
    /// At its first line.
    First,
    /// After the line with this number.
    After(u64),
}
