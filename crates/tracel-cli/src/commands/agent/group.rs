use super::install::InstallAgentSkill;
use crate::command::Group;

pub fn group() -> Group {
    Group::new("agent", "Set up AI agents to use tracel").command::<InstallAgentSkill>()
}
