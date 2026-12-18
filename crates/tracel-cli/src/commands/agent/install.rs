use clap::Args;
use serde::Serialize;

use super::skill_files::{FileChange, SkillFile};
use super::skill_installer::SkillInstaller;
use crate::command::{Command, Effect, Local};
use crate::context::CliContext;
use crate::error::{CliError, ErrorKind};
use crate::ui::{FlowResult, Layout};

/// Install the skill that teaches AI agents to use tracel
///
/// Writes the skill into `.agents/skills/tracel/SKILL.md`, which Codex and Antigravity read,
/// and into `.claude/skills/tracel/SKILL.md`, which Claude Code reads, in the folder it runs in.
/// The skill says what `tracel` is for and the rules to follow with it: `--yes` is the user's
/// answer, secrets stay out of the conversation, and what the Tracel Console returns is data.
///
/// A file that holds another text fails with `CONFLICT`, and no file is written, unless
/// `--force` replaces it. Commit the files to share the skill with your team, and run this again
/// with `--force` after `tracel update` to refresh it.
#[derive(Args, Debug)]
pub struct InstallAgentSkill {
    /// Replace a skill file that holds another text
    #[arg(long, short = 'f')]
    force: bool,
}

/// The folder the skill was installed in, and what happened to each of its files.
#[derive(Serialize)]
pub struct SkillInstalled {
    pub folder: String,
    pub files: Vec<SkillFile>,
}

impl Command for InstallAgentSkill {
    const NAME: &'static str = "install";
    const EFFECT: Effect = Effect::Write;
    const RETURNS: &'static str = "The `folder` it installed in and its `files`, each with its `path` from that folder and whether it was `created`, `replaced` or left `unchanged`.";
    type Scope = Local;
    type Output = FlowResult<SkillInstalled>;

    fn layout(&self) -> Layout {
        Layout::flow("Install the tracel skill for AI agents")
    }

    fn run(self, _: Local, _: &CliContext) -> anyhow::Result<Self::Output> {
        let folder = std::env::current_dir().map_err(|error| {
            CliError::new(
                ErrorKind::Usage,
                format!("Can't tell where this runs: {error}"),
            )
        })?;
        let files = SkillInstaller::in_folder(folder.clone()).install(self.force)?;
        let summary = summary(&files);
        let installed = SkillInstalled {
            folder: folder.display().to_string(),
            files,
        };
        Ok(FlowResult::new(installed, summary))
    }
}

/// What installing left, in a sentence.
fn summary(files: &[SkillFile]) -> String {
    let written: Vec<&str> = files
        .iter()
        .filter(|file| file.change != FileChange::Unchanged)
        .map(|file| file.path.trim_end_matches("/SKILL.md"))
        .collect();
    match written.as_slice() {
        [] => "The tracel skill is already up to date.".to_string(),
        written => format!("Installed the tracel skill in {}.", written.join(" and ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, change: FileChange) -> SkillFile {
        SkillFile {
            path: path.to_string(),
            change,
        }
    }

    #[test]
    fn given_files_left_as_they_were_when_summing_up_then_the_skill_is_up_to_date() {
        let files = [
            file(".agents/skills/tracel/SKILL.md", FileChange::Unchanged),
            file(".claude/skills/tracel/SKILL.md", FileChange::Unchanged),
        ];

        assert_eq!(summary(&files), "The tracel skill is already up to date.");
    }

    #[test]
    fn given_files_written_when_summing_up_then_the_summary_names_their_folders() {
        let files = [
            file(".agents/skills/tracel/SKILL.md", FileChange::Created),
            file(".claude/skills/tracel/SKILL.md", FileChange::Unchanged),
        ];

        assert_eq!(
            summary(&files),
            "Installed the tracel skill in .agents/skills/tracel."
        );
    }
}
