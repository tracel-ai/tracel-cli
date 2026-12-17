use std::fs;
use std::io;
use std::path::PathBuf;

use super::skill::SKILL;
use super::skill_files::{FileChange, SkillFile};
use crate::error::{CliError, ErrorKind};

/// Where agents read the skill, from the folder it is installed in: Codex and Antigravity
/// read `.agents/skills`, and Claude Code reads `.claude/skills`.
const SKILL_PATHS: [&str; 2] = [
    ".agents/skills/tracel/SKILL.md",
    ".claude/skills/tracel/SKILL.md",
];

/// Writes the skill where agents read it.
pub struct SkillInstaller {
    folder: PathBuf,
}

impl SkillInstaller {
    pub fn in_folder(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// Write the skill at every place agents read it, and change nothing when a file there
    /// holds another text, unless `replace`.
    pub fn install(&self, replace: bool) -> Result<Vec<SkillFile>, CliError> {
        if !replace {
            self.refuse_other_text()?;
        }
        SKILL_PATHS.iter().map(|path| self.write(path)).collect()
    }

    fn refuse_other_text(&self) -> Result<(), CliError> {
        let mut other = Vec::new();
        for path in SKILL_PATHS {
            if self.existing(path)?.is_some_and(|text| text != SKILL) {
                other.push(path);
            }
        }
        if other.is_empty() {
            return Ok(());
        }
        Err(CliError::new(
            ErrorKind::Conflict,
            format!("These files hold another text: {}.", other.join(", ")),
        )
        .with_hint("Pass --force to replace them."))
    }

    fn write(&self, relative: &str) -> Result<SkillFile, CliError> {
        let change = match self.existing(relative)? {
            Some(text) if text == SKILL => FileChange::Unchanged,
            Some(_) => FileChange::Replaced,
            None => FileChange::Created,
        };
        if change != FileChange::Unchanged {
            self.put(relative)?;
        }
        Ok(SkillFile {
            path: relative.to_string(),
            change,
        })
    }

    /// The text of the file at `relative`, `None` when there is none.
    fn existing(&self, relative: &str) -> Result<Option<String>, CliError> {
        match fs::read_to_string(self.folder.join(relative)) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(cannot(relative, "read", &error)),
        }
    }

    fn put(&self, relative: &str) -> Result<(), CliError> {
        let path = self.folder.join(relative);
        let made = path.parent().map_or(Ok(()), fs::create_dir_all);
        made.and_then(|()| fs::write(&path, SKILL))
            .map_err(|error| cannot(relative, "write", &error))
    }
}

fn cannot(relative: &str, action: &str, error: &io::Error) -> CliError {
    CliError::new(
        ErrorKind::Usage,
        format!("Can't {action} '{relative}': {error}"),
    )
}

#[cfg(test)]
mod tests {
    use std::fs;

    use rstest::rstest;
    use tempfile::TempDir;

    use super::*;

    fn installer_in(folder: &TempDir) -> SkillInstaller {
        SkillInstaller::in_folder(folder.path().to_path_buf())
    }

    fn kept_in(folder: &TempDir, relative: &str, text: &str) {
        let path = folder.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read_in(folder: &TempDir, relative: &str) -> String {
        fs::read_to_string(folder.path().join(relative)).unwrap()
    }

    #[test]
    fn given_an_empty_folder_when_installing_then_each_agent_finds_the_skill() {
        let folder = TempDir::new().unwrap();

        let files = installer_in(&folder).install(false).unwrap();

        assert!(files.iter().all(|file| file.change == FileChange::Created));
        for path in SKILL_PATHS {
            assert_eq!(read_in(&folder, path), SKILL, "{path}");
        }
    }

    #[test]
    fn given_the_skill_installed_when_installing_again_then_nothing_changes() {
        let folder = TempDir::new().unwrap();
        installer_in(&folder).install(false).unwrap();

        let files = installer_in(&folder).install(false).unwrap();

        assert!(
            files
                .iter()
                .all(|file| file.change == FileChange::Unchanged)
        );
    }

    #[rstest]
    #[case::without_force(false)]
    #[case::with_force(true)]
    fn given_a_file_with_another_text_when_installing_then_only_force_replaces_it(
        #[case] force: bool,
    ) {
        let folder = TempDir::new().unwrap();
        kept_in(&folder, ".claude/skills/tracel/SKILL.md", "my own notes");

        let result = installer_in(&folder).install(force);

        let text = read_in(&folder, ".claude/skills/tracel/SKILL.md");
        assert_eq!(result.is_ok(), force);
        assert_eq!(text == SKILL, force);
    }

    #[test]
    fn given_a_file_with_another_text_when_refusing_to_install_then_no_other_file_is_written() {
        let folder = TempDir::new().unwrap();
        kept_in(&folder, ".claude/skills/tracel/SKILL.md", "my own notes");

        let refused = installer_in(&folder).install(false);

        assert!(refused.is_err());
        assert!(!folder.path().join(".agents").exists());
    }

    #[test]
    fn given_a_skill_folder_that_is_a_link_to_the_other_when_installing_then_it_is_written_once() {
        let folder = TempDir::new().unwrap();
        fs::create_dir_all(folder.path().join(".agents/skills")).unwrap();
        fs::create_dir_all(folder.path().join(".claude")).unwrap();
        link(
            &folder.path().join(".agents/skills"),
            &folder.path().join(".claude/skills"),
        );

        let files = installer_in(&folder).install(false).unwrap();

        let changes: Vec<FileChange> = files.iter().map(|file| file.change).collect();
        assert_eq!(changes, [FileChange::Created, FileChange::Unchanged]);
    }

    #[cfg(unix)]
    fn link(target: &std::path::Path, link: &std::path::Path) {
        std::os::unix::fs::symlink(target, link).unwrap();
    }

    #[cfg(windows)]
    fn link(target: &std::path::Path, link: &std::path::Path) {
        std::os::windows::fs::symlink_dir(target, link).unwrap();
    }
}
