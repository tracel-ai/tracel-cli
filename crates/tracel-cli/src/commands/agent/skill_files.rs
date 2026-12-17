use serde::Serialize;

/// What installing a skill file did to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileChange {
    Created,
    Replaced,
    Unchanged,
}

/// A skill file, by its path from the folder it was installed in.
#[derive(Debug, Serialize)]
pub struct SkillFile {
    pub path: String,
    pub change: FileChange,
}
