/// What the user is told before a cross build starts.
#[derive(Debug, PartialEq, Eq)]
pub enum Notice {
    /// What the build relies on.
    Info(String),
    /// A way the build may fail.
    Warning(String),
}

/// What a cross build needs besides the build driver, and what to tell the user about it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct CrossBuild {
    /// The linker the build is given through cargo's `--config target.<triple>.linker`.
    pub linker: Option<&'static str>,
    /// In the order to tell them.
    pub notices: Vec<Notice>,
}
