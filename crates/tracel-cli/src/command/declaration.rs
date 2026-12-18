use serde::Serialize;

use super::{Argument, Effect, ScopeKind};

/// What a command declares of itself, as the list of the commands tells it.
#[derive(Clone, Debug, Serialize)]
pub struct Declaration {
    /// The words that run it, such as `models aliases delete`.
    pub path: String,
    /// The first line of its help.
    pub summary: String,
    /// How it behaves: what its long help says after the first paragraph, which is its summary.
    /// `None` when its help is only its summary.
    pub details: Option<String>,
    pub effect: Effect,
    pub scope: ScopeKind,
    /// Those its help lists, the flags of its scope among them.
    pub arguments: Vec<Argument>,
    /// One sentence on what its JSON holds.
    pub returns: &'static str,
    #[serde(skip)]
    pub hidden: bool,
}

impl Declaration {
    /// The declaration of the command `command` describes, named by its own name.
    pub fn new(
        command: &clap::Command,
        effect: Effect,
        scope: ScopeKind,
        returns: &'static str,
    ) -> Self {
        Self {
            path: command.get_name().to_string(),
            summary: command
                .get_about()
                .map(ToString::to_string)
                .unwrap_or_default(),
            details: details(command),
            effect,
            scope,
            arguments: command
                .get_arguments()
                .filter(|argument| !argument.is_hide_set())
                .map(Argument::from)
                .collect(),
            returns,
            hidden: command.is_hide_set(),
        }
    }

    /// The declaration of the same command, run from `group`.
    pub fn under(&self, group: &str) -> Self {
        Self {
            path: format!("{group} {}", self.path),
            ..self.clone()
        }
    }

    /// Whether the commands listed show it, which they do unless its help hides it.
    pub fn is_listed(&self) -> bool {
        !self.hidden
    }
}

/// The long help of `command` without its first paragraph, which is its summary.
fn details(command: &clap::Command) -> Option<String> {
    let long_help = command.get_long_about()?.to_string();
    let (_, details) = long_help.split_once("\n\n")?;
    Some(details.trim().to_string()).filter(|details| !details.is_empty())
}

#[cfg(test)]
mod tests {
    use clap::{Arg, Command};
    use rstest::rstest;
    use serde_json::json;

    use super::*;
    use crate::command::{Perform, Tree};

    fn declared(command: Command) -> Declaration {
        Declaration::new(&command, Effect::Spend, ScopeKind::Project, "A piece.")
    }

    fn perform() -> Command {
        Command::new("perform")
            .about("Perform a piece")
            .arg(Arg::new("piece").required(true))
            .arg(Arg::new("mute").long("mute").hide(true))
    }

    #[test]
    fn given_a_command_when_declaring_it_then_it_says_what_it_declares_of_itself() {
        let declaration = declared(perform());

        assert_eq!(declaration.path, "perform");
        assert_eq!(declaration.summary, "Perform a piece");
        assert_eq!(declaration.effect, Effect::Spend);
        assert_eq!(declaration.scope, ScopeKind::Project);
        assert_eq!(declaration.returns, "A piece.");
    }

    #[test]
    fn given_a_command_with_a_hidden_argument_when_declaring_it_then_the_argument_is_left_out() {
        let declaration = declared(perform());

        let names: Vec<&str> = declaration
            .arguments
            .iter()
            .map(|argument| argument.name.as_str())
            .collect();
        assert_eq!(names, ["piece"]);
    }

    #[test]
    fn given_a_command_whose_help_is_one_line_when_declaring_it_then_it_has_no_details() {
        let declaration = declared(Command::new("perform").about("Perform a piece"));

        assert_eq!(declaration.details, None);
    }

    #[test]
    fn given_a_command_whose_help_has_paragraphs_when_declaring_it_then_its_details_are_those_after_the_first()
     {
        let tree = Tree::default().command::<Perform>();

        let declaration = tree.declarations().next().unwrap();

        assert_eq!(declaration.summary, "Perform a piece");
        assert_eq!(
            declaration.details.as_deref(),
            Some(
                "The piece is played to its end, then applauded.\n\nA piece that isn't in the \
                 repertoire fails with `NOT_FOUND`."
            )
        );
    }

    #[test]
    fn given_a_command_without_help_when_declaring_it_then_its_summary_is_empty() {
        let declaration = declared(Command::new("perform"));

        assert_eq!(declaration.summary, "");
    }

    #[test]
    fn given_a_declaration_when_serializing_it_then_it_holds_the_fields_users_read() {
        let declaration = declared(Command::new("perform").about("Perform a piece"));

        let json = serde_json::to_value(&declaration).unwrap();

        assert_eq!(
            json,
            json!({
                "path": "perform",
                "summary": "Perform a piece",
                "details": null,
                "effect": "spend",
                "scope": "project",
                "arguments": [],
                "returns": "A piece.",
            })
        );
    }

    #[test]
    fn given_a_declaration_when_putting_it_under_a_group_then_its_path_starts_with_the_group() {
        let declaration = declared(perform()).under("choir");

        assert_eq!(declaration.path, "choir perform");
    }

    #[rstest]
    #[case::hidden(true, false)]
    #[case::shown(false, true)]
    fn given_a_command_when_declaring_it_then_it_is_listed_unless_its_help_hides_it(
        #[case] hide: bool,
        #[case] listed: bool,
    ) {
        let declaration = declared(perform().hide(hide));

        assert_eq!(declaration.is_listed(), listed);
    }
}
