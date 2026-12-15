use serde::Serialize;

/// A whole list, as `{"items": [...], "total": N}`, for what the Tracel Console sends in one
/// answer rather than by pages.
#[derive(Serialize)]
pub struct Listed<T> {
    pub items: Vec<T>,
    pub total: u64,
}

impl<T> From<Vec<T>> for Listed<T> {
    fn from(items: Vec<T>) -> Self {
        let total = items.len() as u64;
        Self { items, total }
    }
}
