//! What each command's long help says after its summary.

use std::collections::HashMap;

/// The details of the commands `commands` describe, by the words that run each. A command whose
/// help is only its summary has none.
pub fn of(commands: &[clap::Command]) -> HashMap<String, String> {
    commands
        .iter()
        .flat_map(|command| described(command, None))
        .collect()
}

/// The details of `command`, or of the commands under it when it is a group, each by its path,
/// which starts with `group` when there is one.
fn described(command: &clap::Command, group: Option<&str>) -> Vec<(String, String)> {
    let path = match group {
        Some(group) => format!("{group} {}", command.get_name()),
        None => command.get_name().to_string(),
    };
    if command.has_subcommands() {
        return command
            .get_subcommands()
            .flat_map(|subcommand| described(subcommand, Some(&path)))
            .collect();
    }
    after_summary(command)
        .map(|details| (path, details))
        .into_iter()
        .collect()
}

/// The long help of `command` without its first paragraph, which is its summary.
fn after_summary(command: &clap::Command) -> Option<String> {
    let long_help = command.get_long_about()?.to_string();
    let (_, details) = long_help.split_once("\n\n")?;
    Some(details.trim().to_string()).filter(|details| !details.is_empty())
}

#[cfg(test)]
mod tests {
    use clap::Command;

    use super::*;
    use crate::command::{Group, Perform, Tree};

    #[test]
    fn given_a_command_whose_help_is_one_line_when_reading_its_details_then_it_has_none() {
        let commands = [Command::new("perform").about("Perform a piece")];

        let details = of(&commands);

        assert!(details.is_empty(), "{details:?}");
    }

    #[test]
    fn given_a_command_whose_help_has_paragraphs_when_reading_its_details_then_they_are_those_after_the_first()
     {
        let commands = Tree::default().command::<Perform>().clap();

        let details = of(&commands);

        assert_eq!(
            details.get("perform").map(String::as_str),
            Some(
                "The piece is played to its end, then applauded.\n\nA piece that isn't in the \
                 repertoire fails with `NOT_FOUND`."
            )
        );
    }

    #[test]
    fn given_a_group_when_reading_its_details_then_only_its_commands_have_them() {
        let commands = Tree::default()
            .group(Group::new("choir", "Sing together").command::<Perform>())
            .clap();

        let details = of(&commands);

        let paths: Vec<&str> = details.keys().map(String::as_str).collect();
        assert_eq!(paths, ["choir perform"]);
    }
}
